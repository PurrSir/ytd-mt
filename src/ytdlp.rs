//! Running yt-dlp: video info (`-J`) and downloads with live progress.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use serde::Deserialize;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

use crate::aria2::{self, Ended, Endpoint};
use crate::meter::{Meter, Report};
use crate::progress::{
    format_eta, DownloadPaused, DownloadStopped, ProgressHandle, CONVERTING, DOWNLOADING,
    EMBEDDING, MERGING, RETRYING, STARTING,
};
use crate::request::{common_args, is_youtube_url, DownloadKind, DownloadRequest};
use crate::tools::ToolPaths;

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Thumbnail {
    pub url: String,
    #[serde(default)]
    pub width: Option<u32>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Format {
    pub format_id: String,
    #[serde(default)]
    pub ext: String,
    #[serde(default)]
    pub vcodec: Option<String>,
    #[serde(default)]
    pub acodec: Option<String>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub fps: Option<f64>,
    #[serde(default)]
    pub abr: Option<f64>,
    #[serde(default)]
    pub tbr: Option<f64>,
    #[serde(default)]
    pub filesize: Option<u64>,
    #[serde(default)]
    pub filesize_approx: Option<u64>,
    #[serde(default)]
    pub format_note: Option<String>,
    /// The language of the stream's sound, when the site says: `en`, `pt-BR`,
    /// or `en.desc` for a track describing what is seen. A stream without
    /// sound has none.
    #[serde(default)]
    pub language: Option<String>,
    /// How much yt-dlp prefers this stream's language (higher comes first):
    /// YouTube gives its original track 10, the one played by default 5,
    /// another language -1 and a descriptive track -10.
    #[serde(default)]
    pub language_preference: Option<i32>,
}

fn real_codec(codec: &Option<String>) -> bool {
    codec
        .as_deref()
        .is_some_and(|c| !c.is_empty() && c != "none")
}

impl Format {
    pub fn has_video(&self) -> bool {
        real_codec(&self.vcodec)
    }

    pub fn has_audio(&self) -> bool {
        real_codec(&self.acodec)
    }

    pub fn size(&self) -> Option<u64> {
        self.filesize.or(self.filesize_approx)
    }

    fn short_codec(codec: &Option<String>) -> String {
        codec
            .as_deref()
            .and_then(|c| c.split('.').next())
            .unwrap_or("")
            .to_string()
    }

    /// The stream's sound track as yt-dlp tells of it: `English`,
    /// `German (dubbed)`, `English (original)`. `None` without sound, or when
    /// nothing says which language it is in.
    pub fn track(&self) -> Option<String> {
        if !self.has_audio() {
            return None;
        }
        let mut track = crate::langs::name(self.language.as_deref()?.trim());
        if track.is_empty() {
            return None;
        }
        // YouTube names a dubbed track so in its note.
        let note = self.format_note.as_deref().unwrap_or("").to_lowercase();
        let mut hints = Vec::new();
        if note.contains("original") {
            hints.push("original");
        }
        if note.contains("auto-dubbed") {
            hints.push("auto-dubbed");
        } else if note.contains("dubbed") {
            hints.push("dubbed");
        }
        if !hints.is_empty() {
            track = format!("{track} ({})", hints.join(", "));
        }
        Some(track)
    }

    /// `1080p60 · mp4 · avc1 · 120.3 MB` / `129 kbps · m4a · mp4a · English · 2.86 MB`.
    pub fn label(&self) -> String {
        let mut parts = Vec::new();
        if self.has_video() {
            let mut res = self
                .height
                .map(|h| format!("{h}p"))
                .unwrap_or_else(|| self.format_note.clone().unwrap_or_default());
            if let Some(fps) = self.fps.filter(|fps| *fps > 30.5) {
                res.push_str(&format!("{}", fps.round() as u32));
            }
            parts.push(res);
        } else if let Some(abr) = self.abr.or(self.tbr) {
            parts.push(format!("{} kbps", abr.round() as u32));
        }
        parts.push(self.ext.clone());
        if self.has_video() {
            parts.push(Self::short_codec(&self.vcodec));
        }
        if self.has_audio() && !self.has_video() {
            parts.push(Self::short_codec(&self.acodec));
        }
        if let Some(track) = self.track() {
            parts.push(track);
        }
        if self.format_id.ends_with("-drc") {
            parts.push("stable volume".to_string());
        }
        if let Some(size) = self.size() {
            parts.push(crate::progress::format_size(size));
        }
        parts.retain(|part| !part.is_empty());
        parts.join(" · ")
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct VideoInfo {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub uploader: Option<String>,
    #[serde(default)]
    pub duration: Option<f64>,
    #[serde(default)]
    pub thumbnail: Option<String>,
    #[serde(default)]
    pub thumbnails: Vec<Thumbnail>,
    #[serde(default)]
    pub webpage_url: Option<String>,
    /// The language of the video itself, when the site says.
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default)]
    pub formats: Vec<Format>,
}

impl VideoInfo {
    /// Video streams to offer, best first. A merge to mp4 offers only mp4
    /// video (as the Node CLI did), so the merge never re-encodes.
    pub fn video_choices(&self, kind: DownloadKind) -> Vec<&Format> {
        let mut list: Vec<&Format> = self
            .formats
            .iter()
            .filter(|f| match kind {
                DownloadKind::Merged => f.has_video() && !f.has_audio() && f.ext == "mp4",
                DownloadKind::Video => f.has_video() && !f.has_audio(),
                DownloadKind::Single => f.has_video() && f.has_audio(),
                DownloadKind::Audio => false,
            })
            .collect();
        list.sort_by(|a, b| {
            let key = |f: &Format| {
                (
                    f.height.unwrap_or(0),
                    f.fps.unwrap_or(0.0) as u32,
                    f.tbr.unwrap_or(0.0) as u64,
                )
            };
            key(b).cmp(&key(a))
        });
        list
    }

    /// Audio streams to offer, best first: the language yt-dlp prefers
    /// first (a video's own track before dubbed ones), then regular tracks
    /// before "stable volume" (DRC) ones, then by bitrate. A merge offers
    /// only m4a.
    pub fn audio_choices(&self, kind: DownloadKind) -> Vec<&Format> {
        let mut list: Vec<&Format> = self
            .formats
            .iter()
            .filter(|f| match kind {
                DownloadKind::Merged => f.has_audio() && !f.has_video() && f.ext == "m4a",
                DownloadKind::Audio => f.has_audio() && !f.has_video(),
                _ => false,
            })
            .collect();
        list.sort_by(|a, b| {
            let key = |f: &Format| {
                (
                    f.language_preference.unwrap_or(0),
                    !f.format_id.ends_with("-drc"),
                    (f.abr.or(f.tbr).unwrap_or(0.0) * 10.0) as u64,
                )
            };
            key(b).cmp(&key(a))
        });
        list
    }

    pub fn format(&self, id: &str) -> Option<&Format> {
        self.formats.iter().find(|f| f.format_id == id)
    }

    /// The sound tracks the video offers, named as [`Format::track`] does
    /// (`English (original)`, `German (dubbed)`), each once, best first as
    /// the audio choice lists them, then those of streams with picture.
    /// Empty when nothing says.
    pub fn sound_tracks(&self) -> Vec<String> {
        let mut streams = self.audio_choices(DownloadKind::Audio);
        streams.extend(self.formats.iter().filter(|format| format.has_video()));
        let mut tracks = Vec::new();
        for format in streams {
            if let Some(track) = format.track() {
                if !tracks.contains(&track) {
                    tracks.push(track);
                }
            }
        }
        tracks
    }

    /// The video's own language, named, when the site says.
    pub fn language_name(&self) -> Option<String> {
        let name = crate::langs::name(self.language.as_deref()?.trim());
        (!name.is_empty()).then_some(name)
    }

    /// The language of the sound a download of `kind` with these streams
    /// has, as a code (`en`, `pt-BR`): the sound stream's own, else the
    /// video's. Without `audio`, what yt-dlp would take as the best sound
    /// stream stands in. `None` when there is no sound, or nothing says.
    pub fn sound_language(
        &self,
        kind: DownloadKind,
        video: Option<&str>,
        audio: Option<&str>,
    ) -> Option<String> {
        let stream = match (kind.needs_audio(), audio, video) {
            (true, Some(id), _) => self.format(id),
            (true, None, _) => self.audio_choices(kind).first().copied(),
            (false, _, Some(id)) => self.format(id),
            (false, _, None) => None,
        }?;
        if !stream.has_audio() {
            return None;
        }
        let said = |code: &Option<String>| {
            code.as_deref()
                .map(str::trim)
                .filter(|code| !code.is_empty())
                .map(str::to_string)
        };
        said(&stream.language).or_else(|| said(&self.language))
    }

    /// A JPEG thumbnail around 480 px wide (decoders for it are small and
    /// it is quick to fetch), else whatever yt-dlp lists as the main one.
    pub fn thumbnail_url(&self) -> Option<String> {
        let jpg = |t: &&Thumbnail| {
            let path = t.url.split('?').next().unwrap_or("");
            path.ends_with(".jpg")
        };
        self.thumbnails
            .iter()
            .filter(jpg)
            .filter(|t| t.width.is_none_or(|w| w <= 720))
            .max_by_key(|t| t.width.unwrap_or(0))
            .map(|t| t.url.clone())
            .or_else(|| self.thumbnail.clone())
    }

    pub fn duration_text(&self) -> String {
        let Some(total) = self.duration else {
            return String::new();
        };
        let total = total.round() as u64;
        let (h, m, s) = (total / 3600, (total % 3600) / 60, total % 60);
        if h > 0 {
            format!("{h}:{m:02}:{s:02}")
        } else {
            format!("{m}:{s:02}")
        }
    }
}

fn command(tools: &ToolPaths, args: Vec<OsString>) -> Command {
    let mut cmd = Command::new(&tools.ytdlp);
    cmd.args(args)
        .env("PYTHONIOENCODING", "utf-8")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    {
        // CREATE_NO_WINDOW: no console flashes up behind the GUI.
        cmd.creation_flags(0x0800_0000);
    }
    #[cfg(unix)]
    {
        // Own process group, so `kill_tree` reaches yt-dlp's inner process.
        cmd.process_group(0);
    }
    cmd
}

/// End yt-dlp and everything it started. The release builds are
/// single-file PyInstaller apps: a launcher runs the real yt-dlp as a child,
/// and killing only the launcher leaves that child downloading.
async fn kill_tree(child: &mut tokio::process::Child) {
    if let Some(pid) = child.id() {
        #[cfg(windows)]
        {
            let _ = Command::new("taskkill")
                .args(["/T", "/F", "/PID", &pid.to_string()])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .creation_flags(0x0800_0000)
                .status()
                .await;
        }
        #[cfg(unix)]
        {
            let _ = Command::new("kill")
                .args(["-KILL", "--", &format!("-{pid}")])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .await;
        }
    }
    let _ = child.kill().await;
    let _ = child.wait().await;
}

/// The most useful line of yt-dlp's stderr for an error message.
fn error_line(stderr: &str) -> String {
    let lines: Vec<&str> = stderr
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    lines
        .iter()
        .rev()
        .find(|line| line.starts_with("ERROR:"))
        .or(lines.last())
        .map(|line| line.trim_start_matches("ERROR:").trim().to_string())
        .unwrap_or_else(|| "yt-dlp failed".to_string())
}

/// `yt-dlp -J` for one video.
pub async fn fetch_info(tools: &ToolPaths, url: &str) -> Result<VideoInfo> {
    let mut args = common_args(tools, url);
    args.extend(["-J", "--no-playlist", "--no-warnings", "--"].map(OsString::from));
    args.push(url.into());
    let output = command(tools, args)
        .output()
        .await
        .with_context(|| format!("failed to run {}", tools.ytdlp.display()))?;
    if !output.status.success() {
        bail!("{}", error_line(&String::from_utf8_lossy(&output.stderr)));
    }
    let info: VideoInfo =
        serde_json::from_slice(&output.stdout).context("yt-dlp returned unexpected JSON")?;
    if info.formats.is_empty() {
        bail!("no downloadable formats found");
    }
    Ok(info)
}

/// Seconds to wait before a video's page is read again after the connection
/// dropped. yt-dlp makes one attempt on a page, whatever `--retries` says:
/// a link that drops for a moment fails the whole fetch.
pub const FETCH_WAITS: [u64; 3] = [2, 4, 8];

/// [`fetch_info`] again after a connection error, waiting [`FETCH_WAITS`]
/// between tries and calling `waiting` with what is going on each time.
/// Any other error comes back at once, and so does the last one once the
/// waits run out.
pub async fn fetch_info_retrying(
    tools: &ToolPaths,
    url: &str,
    waiting: impl FnMut(String),
) -> Result<VideoInfo> {
    fetch_info_waiting(tools, url, &FETCH_WAITS, waiting).await
}

/// [`fetch_info_retrying`] with the waits as given (tests pass short ones).
async fn fetch_info_waiting(
    tools: &ToolPaths,
    url: &str,
    waits: &[u64],
    mut waiting: impl FnMut(String),
) -> Result<VideoInfo> {
    let mut waits = waits.iter().copied();
    loop {
        let error = match fetch_info(tools, url).await {
            Ok(info) => return Ok(info),
            Err(error) => error,
        };
        if !is_connection_error(&format!("{error:#}")) {
            return Err(error);
        }
        let Some(wait) = waits.next() else {
            return Err(error);
        };
        waiting(format!(
            "{}; reading the page again in {wait} s",
            short_reason(&format!("{error:#}"))
        ));
        tokio::time::sleep(Duration::from_secs(wait)).await;
    }
}

/// A short public video used to check a sign-in when no URL is at hand.
pub const COOKIE_TEST_URL: &str = "https://www.youtube.com/watch?v=jNQXAC9IVRw";

/// The link a sign-in test runs on for `url`: the sign-in is only sent to
/// YouTube, so other links are tested on a short public YouTube video.
pub fn cookie_test_url(url: &str) -> &str {
    if is_youtube_url(url) {
        url
    } else {
        COOKIE_TEST_URL
    }
}

/// Try `source` on `url` (see [`cookie_test_url`]) before saving it. On success it returns the video's
/// info, so the caller can show it without a second run (each run reads the
/// browser's cookies, which on macOS can mean another keychain prompt). The
/// error is a plain-words reason (locked, encrypted, not signed in…) ready
/// to show the user.
pub async fn test_cookies(
    tools: &ToolPaths,
    source: &crate::cookies::CookieSource,
    url: &str,
) -> std::result::Result<VideoInfo, String> {
    let mut with_cookies = tools.clone();
    with_cookies.cookies = Some(source.clone());
    fetch_info(&with_cookies, cookie_test_url(url))
        .await
        .map_err(|error| crate::cookies::explain(source, &format!("{error:#}")))
}

/// `yt-dlp --version`.
pub async fn version(tools: &ToolPaths) -> Result<String> {
    let output = command(tools, vec!["--version".into()]).output().await?;
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

#[derive(Debug, PartialEq)]
enum Line {
    Progress {
        downloaded: u64,
        total: Option<u64>,
        /// `total` is yt-dlp's running estimate (fragmented streams), not
        /// the real size: it moves as fragments arrive.
        estimated: bool,
        speed: Option<f64>,
        eta: Option<u64>,
        format: String,
        /// yt-dlp's own line, exact (`[ytd]`); aria2c's summary is rounded.
        exact: bool,
    },
    Postprocess {
        started: bool,
        name: String,
    },
    /// `before_dl`: extraction is over and the transfer of the named
    /// format begins.
    Start(String),
    /// yt-dlp lost the stream and reconnects: `[download] Got error: …`.
    Retry {
        /// `3/20`: the try, out of those allowed.
        attempt: String,
        reason: String,
    },
    File(PathBuf),
    Other,
}

fn num<T: std::str::FromStr>(token: Option<&str>) -> Option<T> {
    token
        .filter(|t| *t != "NA" && *t != "None")
        .and_then(|t| t.parse().ok())
}

fn parse_line(line: &str) -> Line {
    let line = line.trim_end_matches(['\r', '\n']);
    if let Some(rest) = line.strip_prefix("[ytd-file] ") {
        return Line::File(PathBuf::from(rest.trim()));
    }
    if let Some(format) = line.strip_prefix("[ytd-start]") {
        return Line::Start(format.trim().to_string());
    }
    // "[download] Got error: (… Connection reset by peer'…). Retrying (3/20)..."
    if let Some(rest) = line.strip_prefix("[download] Got error:") {
        if let Some((reason, rest)) = rest.split_once(". Retrying (") {
            return Line::Retry {
                attempt: rest.split(')').next().unwrap_or_default().to_string(),
                reason: reason.trim().to_string(),
            };
        }
    }
    if let Some(rest) = line.strip_prefix("[ytd-pp] ") {
        let mut tokens = rest.split_whitespace();
        let started = tokens.next() == Some("started");
        let name = tokens.next().unwrap_or("").to_string();
        return Line::Postprocess { started, name };
    }
    if let Some(rest) = line.strip_prefix("[ytd] ") {
        let tokens: Vec<&str> = rest.split_whitespace().collect();
        let get = |i: usize| tokens.get(i).copied();
        let downloaded = num::<f64>(get(0)).map(|v| v as u64).unwrap_or(0);
        let exact = num::<f64>(get(1)).map(|v| v as u64).filter(|v| *v > 0);
        let estimate = num::<f64>(get(2)).map(|v| v as u64).filter(|v| *v > 0);
        return Line::Progress {
            downloaded,
            total: exact.or(estimate),
            estimated: exact.is_none() && estimate.is_some(),
            speed: num::<f64>(get(3)),
            eta: num::<f64>(get(4)).map(|v| v as u64),
            format: get(5).unwrap_or("").to_string(),
            exact: true,
        };
    }
    // aria2c's summary once a second:
    // "[#c16313 2.2MiB/47MiB(4%) CN:4 DL:2.2MiB ETA:19s]". It is a progress
    // line of the stream it names (a merge runs aria2c for video, then for
    // audio), in sizes aria2c rounds. While its interface answers, the exact
    // counts come from there instead.
    if let Some(rest) = line.strip_prefix("[#") {
        if let Some(progress) = aria2_progress(rest) {
            return progress;
        }
    }
    Line::Other
}

/// aria2c's summary line without its `[#`: `<id> <downloaded>/<total>(<n>%) CN:<n> DL:<speed> [ETA:<time>]`.
fn aria2_progress(rest: &str) -> Option<Line> {
    let tokens: Vec<&str> = rest
        .split_whitespace()
        .map(|token| token.trim_end_matches(']'))
        .collect();
    let (done, total) = tokens.get(1)?.split_once('/')?;
    let total = total.split_once('(').map_or(total, |(before, _)| before);
    let field = |prefix: &str| tokens.iter().find_map(|token| token.strip_prefix(prefix));
    Some(Line::Progress {
        downloaded: aria2_size(done)?,
        total: aria2_size(total).filter(|total| *total > 0),
        estimated: false,
        speed: field("DL:").and_then(aria2_size).map(|bytes| bytes as f64),
        eta: field("ETA:").and_then(aria2_eta),
        format: tokens[0].to_string(),
        exact: false,
    })
}

/// A size or speed as aria2c prints it: `0B`, `1.0KiB`, `2.2MiB`, `1.5GiB`.
fn aria2_size(text: &str) -> Option<u64> {
    let at = text
        .find(|ch: char| !ch.is_ascii_digit() && ch != '.')
        .unwrap_or(text.len());
    let (number, unit) = text.split_at(at);
    let factor = match unit {
        "" | "B" => 1.0,
        "KiB" => 1024.0,
        "MiB" => 1024.0 * 1024.0,
        "GiB" => 1024.0 * 1024.0 * 1024.0,
        "TiB" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        _ => return None,
    };
    Some((number.parse::<f64>().ok()? * factor) as u64)
}

/// Time left as aria2c prints it: `19s`, `1m2s`, `1h2m3s`.
fn aria2_eta(text: &str) -> Option<u64> {
    let mut seconds = 0.0;
    let mut number = String::new();
    for ch in text.chars() {
        if ch.is_ascii_digit() {
            number.push(ch);
            continue;
        }
        seconds += number.parse::<f64>().ok()?
            * match ch {
                's' => 1.0,
                'm' => 60.0,
                'h' => 3600.0,
                'd' => 86400.0,
                _ => return None,
            };
        number.clear();
    }
    number.is_empty().then_some(seconds as u64)
}

/// The status a line moves a download to. The job stays `starting` (a
/// sliding bar) through extraction and the YouTube check, and becomes
/// `downloading` at the first sign of the transfer: the `before_dl` marker or
/// a progress line, whichever comes first.
fn status_for(line: &Line, started: bool) -> Option<&'static str> {
    match line {
        Line::Start(_) | Line::Progress { .. } if !started => Some(DOWNLOADING),
        Line::Postprocess {
            started: true,
            name,
        } if !runs_before_transfer(name) => match name.as_str() {
            "Merger" => Some(MERGING),
            "ExtractAudio" | "VideoConvertor" | "VideoRemuxer" => Some(CONVERTING),
            name if is_embed_step(name) => Some(EMBEDDING),
            _ => None,
        },
        _ => None,
    }
}

/// A postprocessor yt-dlp runs after the stream was announced and before the
/// transfer begins: the cover's conversion (`--convert-thumbnails`). It is
/// no sign that the download is over.
fn runs_before_transfer(name: &str) -> bool {
    name == "ThumbnailsConvertor"
}

/// The steps that write the cover and tags into the finished file, as yt-dlp
/// names them (without the "FFmpeg" prefix).
fn is_embed_step(name: &str) -> bool {
    matches!(name, "EmbedThumbnail" | "Metadata")
}

/// What a retry leaves out after an embed step failed.
/// Ordered: `Everything` includes `Cover`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Dropped {
    Cover,
    Everything,
}

impl Dropped {
    /// The step that was running when yt-dlp failed. `ThumbnailsConvertor`
    /// (from `--convert-thumbnails`) runs before the transfer, so it only
    /// counts while it is still running, not for a later failure.
    fn after(step: &str) -> Option<Self> {
        match step {
            "EmbedThumbnail" | "ThumbnailsConvertor" => Some(Self::Cover),
            "Metadata" => Some(Self::Everything),
            _ => None,
        }
    }

    fn note(self) -> &'static str {
        match self {
            Self::Cover => SAVED_WITHOUT_COVER,
            Self::Everything => SAVED_BARE,
        }
    }
}

/// yt-dlp failed inside an embed step.
#[derive(Debug)]
struct EmbedFailed {
    message: String,
    dropped: Dropped,
}

impl std::fmt::Display for EmbedFailed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for EmbedFailed {}

/// Shown with a job whose cover could not be added.
pub const SAVED_WITHOUT_COVER: &str = "saved without cover";
/// Shown with a job whose tags could not be added (the cover goes too).
pub const SAVED_BARE: &str = "saved without cover, tags or chapters";

/// What yt-dlp prints when the connection, not the video, is the problem,
/// each sign with the few words the queue says for it.
const CONNECTION_SIGNS: [(&str, &str); 30] = [
    ("Connection reset by peer", "connection reset"),
    ("ConnectionResetError", "connection reset"),
    ("Connection refused", "connection refused"),
    ("Connection aborted", "connection aborted"),
    ("Connection broken", "connection broken"),
    ("RemoteDisconnected", "connection closed early"),
    ("Remote end closed connection", "connection closed early"),
    ("Server disconnected", "connection closed early"),
    ("Empty reply from server", "empty reply from the server"),
    // aria2c's words.
    ("Got EOF from the server", "connection closed early"),
    ("Timeout.", "timed out"),
    ("Failed to receive data", "connection dropped"),
    ("bytes read,", "incomplete read"),
    ("IncompleteRead", "incomplete read"),
    ("ProtocolError", "protocol error"),
    ("SSL_ERROR_SYSCALL", "connection dropped"),
    ("UNEXPECTED_EOF_WHILE_READING", "connection dropped"),
    (
        "EOF occurred in violation of protocol",
        "connection dropped",
    ),
    ("Gateway Timeout", "server error"),
    ("timed out", "timed out"),
    (
        "Temporary failure in name resolution",
        "name resolution failed",
    ),
    ("Name or service not known", "name resolution failed"),
    ("getaddrinfo failed", "name resolution failed"),
    ("nodename nor servname", "name resolution failed"),
    ("Network is unreachable", "no network"),
    ("No route to host", "no network"),
    ("Network is down", "no network"),
    ("Internal Server Error", "server error"),
    ("Bad Gateway", "server error"),
    ("Service Unavailable", "server error"),
];

/// The words for the connection error showing in `text`, if any. yt-dlp
/// saying it gave up on a stream counts too, whatever the error looked like.
fn connection_sign(text: &str) -> Option<&'static str> {
    if let Some((_, words)) = CONNECTION_SIGNS
        .iter()
        .find(|(sign, _)| text.contains(sign))
    {
        return Some(words);
    }
    // "HTTP Error 503", "HTTP Error 524": the server's own failures.
    if has_5xx(text) {
        return Some("server error");
    }
    ["Got error:", "Giving up after"]
        .iter()
        .all(|part| text.contains(part))
        .then_some("connection dropped")
}

/// "HTTP Error 500" to "HTTP Error 599".
fn has_5xx(text: &str) -> bool {
    let digit = |at: usize| text[at..].starts_with(|c: char| c.is_ascii_digit());
    text.match_indices("HTTP Error 5")
        .any(|(at, _)| digit(at + 12) && digit(at + 13))
}

/// A connection error in a few words, for the queue.
fn short_reason(text: &str) -> &'static str {
    connection_sign(text).unwrap_or("connection dropped")
}

/// Whether a dropped connection, rather than the video or the request, made
/// yt-dlp fail: a later run then carries on from the partial files.
pub fn is_connection_error(text: &str) -> bool {
    connection_sign(text).is_some()
}

/// yt-dlp failed because the connection dropped (see [`is_connection_error`]).
/// Added to its error, so [`download_retrying`] can tell those apart.
#[derive(Debug)]
struct ConnectionDropped;

impl std::fmt::Display for ConnectionDropped {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the connection dropped")
    }
}

/// yt-dlp's `ERROR:` lines: what it failed on. What it only warned about
/// on the way is not its verdict.
fn error_lines(stderr: &str) -> String {
    stderr
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("ERROR:"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// yt-dlp's failure, as [`error_line`] words it, marked as a dropped
/// connection when its errors say so.
fn failed(stderr: &str) -> anyhow::Error {
    let error = anyhow::anyhow!("{}", error_line(stderr));
    if is_connection_error(&error_lines(stderr)) {
        error.context(ConnectionDropped)
    } else {
        error
    }
}

/// [`failed`], with what aria2c printed when yt-dlp ran it: yt-dlp only says
/// that aria2c exited, aria2c says why. A stream that was coming and then
/// stopped is a dropped connection whatever aria2c calls it ("Got EOF from
/// the server", "Failed to receive data, cause: protocol error"): the pieces
/// it had stay, and a later run goes on from them. So is a link whose error
/// is known before a byte arrived; anything else fails at once.
fn failed_with(stderr: &str, aria2: &str, got_bytes: bool) -> anyhow::Error {
    if let Some(reason) = aria2_reason(aria2) {
        let error = anyhow::anyhow!("{reason}");
        if got_bytes || is_connection_error(&reason) {
            return error.context(ConnectionDropped);
        }
        return error;
    }
    failed(stderr)
}

/// The last exception aria2c reported, in its words:
/// `Exception: [DownloadCommand.cc:234] errorCode=1 Got EOF from the server.`
fn aria2_reason(aria2: &str) -> Option<String> {
    aria2.lines().rev().find_map(|line| {
        let (_, text) = line.split_once("Exception: ")?;
        let reason = text
            .split_once("errorCode=")
            .and_then(|(_, rest)| rest.split_once(' '))
            .map_or(text, |(_, reason)| reason);
        Some(reason.trim().to_string())
    })
}

/// How much shorter than the video a trimmed file's audio may be before it
/// counts as cut off (encoders pad the two streams by a few frames).
const SHORT_AUDIO_SLACK: f64 = 1.0;

/// Seconds to wait before yt-dlp runs again after it gave up on a dropped
/// connection, one per try. A run that brought more bytes starts the list
/// over, so a link that drops every few minutes still gets there; when the
/// tries run out without a byte gained, the job fails.
pub const RETRY_WAITS: [u64; 6] = [5, 10, 20, 40, 60, 60];

/// How long a stream may bring nothing at all before it is started again.
/// A connection can stay open and stay silent: aria2c, which fetches a
/// split stream, has no timeout for that (yt-dlp's own downloader has), and
/// nothing would ever say so. One to YouTube did for minutes on end, the
/// row showing 0 B/s. Only a split stream is watched, where the exact count
/// comes from aria2c's interface.
pub const SILENT: Duration = Duration::from_secs(30);

/// Run one download and return the final file. Pause and stop kill yt-dlp
/// and come back as [`DownloadPaused`] / [`DownloadStopped`]; a later run
/// with the same request continues from yt-dlp's `.part` files.
///
/// A run that fails because the connection dropped is started again after
/// [`RETRY_WAITS`], from those same files, for as long as each run brings
/// more bytes (yt-dlp reconnects on its own first; see the `--retries`
/// arguments in `DownloadRequest::ytdlp_args`). The job shows **retrying**
/// meanwhile.
///
/// A trim is always checked, also when yt-dlp found the file already there:
/// when its audio ends well before its video, the audio connection may have
/// dropped while ffmpeg re-encoded (ffmpeg still exits 0). The file is
/// renamed "<name> (short audio).<ext>" and downloaded once more. A new
/// file whose audio is as long as the marked one's means the video's own
/// audio track is shorter: it is kept and the marked one removed. Still
/// short by a different amount: the job fails, keeping the longer file
/// under the marked name. A known-short file never stays under the final
/// name, so a retry after a failure, or a resume after a pause, always
/// downloads or checks again.
pub async fn download(
    tools: &ToolPaths,
    request: &DownloadRequest,
    progress: &ProgressHandle,
) -> Result<PathBuf> {
    let mut dropped = None;
    let file =
        download_retrying(tools, request, progress, &RETRY_WAITS, SILENT, &mut dropped).await?;
    // Only once the file is final: a trim check can still reject it.
    if let Some(dropped) = dropped {
        progress.set_note(dropped.note());
    }
    Ok(file)
}

/// [`download`] with the waits and the silent limit as given (tests pass
/// short ones).
#[allow(clippy::too_many_arguments)]
async fn download_retrying(
    tools: &ToolPaths,
    request: &DownloadRequest,
    progress: &ProgressHandle,
    waits: &[u64],
    silent: Duration,
    dropped: &mut Option<Dropped>,
) -> Result<PathBuf> {
    let result = download_runs(tools, request, progress, waits, silent, dropped).await;
    // Stopped between two runs, while it waited: yt-dlp was not there to
    // remove the partial files itself. (A run that was stopped did.)
    if result
        .as_ref()
        .err()
        .is_some_and(crate::progress::is_stopped)
    {
        let request = request.clone();
        let _ = tokio::task::spawn_blocking(move || remove_partials(&request)).await;
    }
    result
}

/// The runs of [`download_retrying`]: one after another while each brings
/// more bytes.
async fn download_runs(
    tools: &ToolPaths,
    request: &DownloadRequest,
    progress: &ProgressHandle,
    waits: &[u64],
    silent: Duration,
    dropped: &mut Option<Dropped>,
) -> Result<PathBuf> {
    let mut pending = waits.iter().copied();
    let mut tries = 0;
    let mut since = Instant::now();
    let mut had = partial_bytes(&request.partial_dir()).await;
    loop {
        tries += 1;
        let error = match download_checked(tools, request, progress, dropped, silent).await {
            Ok(file) => return Ok(file),
            Err(error) => error,
        };
        if crate::progress::is_stopped(&error) || crate::progress::is_pause_abort(&error) {
            return Err(error);
        }
        if error.downcast_ref::<ConnectionDropped>().is_none() {
            return Err(error);
        }
        // yt-dlp already reconnected as often as it was told to. A new run
        // carries on from the partial files; one that added none of its own
        // means the connection is gone, not just flaky.
        let has = partial_bytes(&request.partial_dir()).await;
        if has > had {
            pending = waits.iter().copied();
            tries = 0;
            since = Instant::now();
        }
        had = has;
        let reason = short_reason(&format!("{}", error.root_cause()));
        let Some(wait) = pending.next() else {
            bail!(
                "{}: the connection kept dropping, and {tries} tries in {} brought no more bytes. Check the connection, then try again.",
                error.root_cause(),
                format_eta(Some(since.elapsed()))
            );
        };
        let more = pending.clone().count();
        let after = match more {
            0 => String::new(),
            more => format!(" ({more} more after that)"),
        };
        progress.set_status(RETRYING);
        progress.set_rate(None, None);
        progress.set_detail(Some(&format!("{reason}; trying again in {wait} s{after}")));
        let waited = controlled(progress, tokio::time::sleep(Duration::from_secs(wait))).await;
        progress.set_detail(None);
        waited?;
        progress.restart_bar();
    }
}

/// [`download`] without the closing note; `dropped` says what an embed retry
/// left out.
async fn download_checked(
    tools: &ToolPaths,
    request: &DownloadRequest,
    progress: &ProgressHandle,
    dropped: &mut Option<Dropped>,
    silent: Duration,
) -> Result<PathBuf> {
    let mut request = request.clone();
    let request = &mut request;
    let mut cover = true;
    // A new run brings back what the last one left out: it may well manage
    // it this time.
    *dropped = None;
    for attempt in 0..2 {
        if attempt > 0 {
            progress.set_status(STARTING);
            progress.set_position(0);
            progress.set_length(0);
        }
        let file = loop {
            match download_once(tools, request, progress, cover, silent).await {
                Ok(file) => break file,
                // Run again without what failed. When the media is already
                // complete in the job's folder yt-dlp prints no progress, so
                // the sizes shown so far are kept.
                Err(error) => {
                    let Some(failed) = error
                        .downcast_ref::<EmbedFailed>()
                        .filter(|failed| dropped.is_none_or(|d| failed.dropped > d))
                    else {
                        return Err(error);
                    };
                    match failed.dropped {
                        Dropped::Cover => cover = false,
                        Dropped::Everything => request.embed = false,
                    }
                    *dropped = Some(failed.dropped);
                    progress.set_status(STARTING);
                }
            }
        };
        if !request.trim().is_set() {
            return Ok(file);
        }
        let marked = short_audio_name(&file);
        let Some(now) = controlled(progress, audio_shortfall(tools, &file)).await? else {
            let _ = std::fs::remove_file(&marked);
            return Ok(file);
        };
        if !marked.exists() {
            // First short result: keep it aside (marked) and fetch again.
            std::fs::rename(&file, &marked)
                .with_context(|| format!("failed to rename {}", file.display()))?;
            continue;
        }
        // An earlier try of this job was short too (this run, or one before
        // a pause or a failure): compare the two.
        let earlier = controlled(progress, audio_shortfall(tools, &marked)).await?;
        let same = earlier.is_some_and(|e| (e.audio - now.audio).abs() <= SHORT_AUDIO_SLACK);
        if same {
            let _ = std::fs::remove_file(&marked);
            return Ok(file);
        }
        if earlier.is_some_and(|e| e.audio >= now.audio) {
            let _ = std::fs::remove_file(&file);
        } else {
            std::fs::rename(&file, &marked)
                .with_context(|| format!("failed to rename {}", file.display()))?;
        }
        bail!(
            "the trimmed file's audio stops {:.0} s before its video, at a different point on each try: the connection to YouTube likely dropped while ffmpeg re-encoded. The longer file was kept as {}. Try again, or trim a shorter part.",
            now.gap(),
            marked.display()
        );
    }
    bail!("the trimmed file's audio stopped early twice; try again")
}

/// Where a trim whose audio came out short is kept: "<name> (short
/// audio).<ext>" beside it.
fn short_audio_name(file: &Path) -> PathBuf {
    let stem = file
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let name = match file.extension() {
        Some(ext) => format!("{stem} (short audio).{}", ext.to_string_lossy()),
        None => format!("{stem} (short audio)"),
    };
    file.with_file_name(name)
}

/// Run `work`, but give up when the job is paused or stopped meanwhile.
async fn controlled<T>(
    progress: &ProgressHandle,
    work: impl std::future::Future<Output = T>,
) -> Result<T> {
    tokio::pin!(work);
    let mut ticker = tokio::time::interval(Duration::from_millis(150));
    loop {
        tokio::select! {
            value = &mut work => return Ok(value),
            _ = ticker.tick() => progress.check_control()?,
        }
    }
}

/// A trimmed file whose audio ends before its video.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shortfall {
    video: f64,
    audio: f64,
}

impl Shortfall {
    fn gap(&self) -> f64 {
        self.video - self.audio
    }
}

/// The lengths of `file`'s video and audio when the audio ends more than
/// [`SHORT_AUDIO_SLACK`] before the video. `None` when it is fine, the file
/// has no audio or no video, or ffprobe can't tell (a check that can't run
/// never fails a download).
async fn audio_shortfall(tools: &ToolPaths, file: &Path) -> Option<Shortfall> {
    let ffprobe = tools
        .ffmpeg_dir()
        .join(crate::tools::exe_for(std::env::consts::OS, "ffprobe"));
    let mut cmd = Command::new(&ffprobe);
    cmd.args([
        "-v",
        "error",
        "-show_entries",
        "stream=codec_type,duration:stream_tags=DURATION:stream_disposition=attached_pic",
        "-of",
        "json",
    ])
    .arg(file)
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::null())
    .kill_on_drop(true);
    #[cfg(windows)]
    {
        cmd.creation_flags(0x0800_0000);
    }
    let output = tokio::time::timeout(Duration::from_secs(60), cmd.output())
        .await
        .ok()?
        .ok()?;
    if !output.status.success() {
        return None;
    }
    shortfall(&String::from_utf8_lossy(&output.stdout))
}

/// [`audio_shortfall`] on ffprobe's JSON. mp4 has a per-stream `duration`;
/// mkv and webm only a `DURATION` tag ("00:14:30.000000000").
fn shortfall(probe: &str) -> Option<Shortfall> {
    #[derive(Deserialize)]
    struct Probe {
        #[serde(default)]
        streams: Vec<Stream>,
    }
    #[derive(Deserialize)]
    struct Stream {
        codec_type: Option<String>,
        duration: Option<String>,
        #[serde(default)]
        tags: BTreeMap<String, String>,
        #[serde(default)]
        disposition: BTreeMap<String, u8>,
    }
    let probe: Probe = serde_json::from_str(probe).ok()?;
    let longest = |kind: &str| {
        probe
            .streams
            .iter()
            .filter(|stream| stream.codec_type.as_deref() == Some(kind))
            // An embedded cover is a "video" stream too.
            .filter(|stream| stream.disposition.get("attached_pic") != Some(&1))
            .filter_map(|stream| {
                let tag = stream
                    .tags
                    .iter()
                    .find(|(key, _)| key.eq_ignore_ascii_case("duration"))
                    .and_then(|(_, value)| clock_seconds(value));
                stream
                    .duration
                    .as_deref()
                    .and_then(|d| d.parse::<f64>().ok())
                    .or(tag)
            })
            .fold(None, |best: Option<f64>, d| {
                Some(best.map_or(d, |b| b.max(d)))
            })
    };
    let found = Shortfall {
        video: longest("video")?,
        audio: longest("audio")?,
    };
    (found.gap() > SHORT_AUDIO_SLACK).then_some(found)
}

/// "00:14:30.000000000" (h:mm:ss.frac) in seconds.
fn clock_seconds(value: &str) -> Option<f64> {
    let mut seconds = 0.0;
    for part in value.trim().split(':') {
        seconds = seconds * 60.0 + part.parse::<f64>().ok()?;
    }
    seconds.is_finite().then_some(seconds)
}

/// One yt-dlp run: the final file. A split stream that brings nothing for
/// `silent` (see [`SILENT`]) is ended here and counts as a dropped
/// connection, so the run starts again from the pieces already there.
async fn download_once(
    tools: &ToolPaths,
    request: &DownloadRequest,
    progress: &ProgressHandle,
    cover: bool,
    silent: Duration,
) -> Result<PathBuf> {
    if tokio::fs::metadata(&request.dir)
        .await
        .is_ok_and(|meta| !meta.is_dir())
    {
        bail!(
            "{} is a file, not a folder: choose another download folder (CLI: --dir)",
            request.dir.display()
        );
    }
    tokio::fs::create_dir_all(&request.dir)
        .await
        .with_context(|| format!("failed to create {}", request.dir.display()))?;
    // A stream split over connections: aria2c's interface tells the exact
    // counts, the pieces and each connection's speed, and aria2c then waits
    // for ytd to end it. Without an endpoint (no free port), it runs as
    // before, on its printed summaries alone.
    let rpc = tools
        .split()
        .filter(|_| !request.trim().is_set())
        .and_then(|_| Endpoint::new().ok());
    let mut child = command(tools, request.ytdlp_args_for(tools, cover, rpc.as_ref()))
        .spawn()
        .with_context(|| format!("failed to run {}", tools.ytdlp.display()))?;
    let stdout = child.stdout.take().context("no stdout")?;
    let stderr = child.stderr.take().context("no stderr")?;

    let expected = if request.trim().is_set() {
        0
    } else {
        request.expected_size
    };
    let meter = Arc::new(Meter::new(expected));
    // Whether the stream's exact counts come from aria2c's interface.
    let watched = rpc.is_some();
    if watched {
        // What the row compares the connections at work with.
        progress.set_max_connections(u32::from(tools.connections));
    }
    // Dropped with the download, however it ends.
    let _watch = rpc.map(|endpoint| {
        Watch(tokio::spawn(watch_aria2(
            endpoint,
            Arc::clone(&meter),
            progress.clone(),
        )))
    });
    if expected > 0 {
        progress.set_length(expected);
    }
    // Progress and the output path come on stdout; yt-dlp writes the
    // postprocessor lines ([ytd-pp]) and errors to stderr, so read both.
    let mut out_lines = BufReader::new(stdout).lines();
    // stderr is read as bytes: a line that is not UTF-8 (a legacy-codepage
    // file name on Windows) must not stop the draining, or yt-dlp blocks on
    // a full pipe and the job hangs.
    // Dropped (closing the pipe) at EOF or on a read error.
    let mut err_reader = Some(BufReader::new(stderr));
    let mut err_buf: Vec<u8> = Vec::new();
    let mut out_open = true;
    let mut stderr = String::new();
    let mut started = false;
    let mut last_step: Option<String> = None;
    // A stream is being fetched (it was announced, and no file or step of
    // the download's end has come of it): the time to watch its bytes.
    let mut transferring = false;
    let mut started_at = Instant::now();
    // What aria2c said at the end, if yt-dlp ran it and it failed.
    let mut aria2 = String::new();
    let mut file: Option<PathBuf> = None;
    let mut ticker = tokio::time::interval(Duration::from_millis(150));
    while out_open || err_reader.is_some() {
        let line = tokio::select! {
            line = out_lines.next_line(), if out_open => {
                match line.context("failed to read yt-dlp output")? {
                    Some(line) => line,
                    None => {
                        out_open = false;
                        continue;
                    }
                }
            }
            // Cancel safe: bytes read before another branch wins stay in
            // err_buf and the next call goes on from there.
            read = async {
                match err_reader.as_mut() {
                    Some(reader) => reader.read_until(b'\n', &mut err_buf).await,
                    None => Ok(0),
                }
            }, if err_reader.is_some() => {
                match read {
                    Ok(0) | Err(_) => {
                        err_reader = None;
                        continue;
                    }
                    Ok(_) => {
                        let line = String::from_utf8_lossy(&err_buf)
                            .trim_end_matches(['\r', '\n'])
                            .to_string();
                        err_buf.clear();
                        stderr.push_str(&line);
                        stderr.push('\n');
                        line
                    }
                }
            }
            _ = ticker.tick() => {
                if let Err(error) = progress.check_control() {
                    kill_tree(&mut child).await;
                    drop(out_lines);
                    drop(err_reader);
                    // A stop can land while a pause is still killing yt-dlp:
                    // look at the flags again, stop wins.
                    let stopped = crate::progress::is_stopped(&error)
                        || progress
                            .check_control()
                            .err()
                            .is_some_and(|e| crate::progress::is_stopped(&e));
                    if stopped {
                        let request = request.clone();
                        let _ = tokio::task::spawn_blocking(move || remove_partials(&request)).await;
                        bail!(DownloadStopped);
                    }
                    bail!(DownloadPaused);
                }
                // A connection that stays open and brings nothing (see
                // `SILENT`): from the stream's start, or from the last byte,
                // whichever is later.
                if transferring && watched {
                    let from = meter
                        .last_moved()
                        .filter(|moved| *moved > started_at)
                        .unwrap_or(started_at);
                    if from.elapsed() >= silent {
                        kill_tree(&mut child).await;
                        drop(out_lines);
                        drop(err_reader);
                        let seconds = silent.as_secs();
                        bail!(anyhow::anyhow!(
                            "the connection brought nothing for {seconds} second{}",
                            if seconds == 1 { "" } else { "s" }
                        )
                        .context(ConnectionDropped));
                    }
                }
                continue;
            }
        };
        let parsed = parse_line(&line);
        if let Some(status) = status_for(&parsed, started) {
            started = true;
            progress.set_status(status);
        }
        match parsed {
            Line::Progress {
                downloaded,
                total,
                estimated,
                speed,
                eta: _,
                format,
                exact,
            } => {
                meter.sample(if exact {
                    Report::Line {
                        format: &format,
                        downloaded,
                        total,
                        estimated,
                    }
                } else {
                    Report::Summary {
                        gid: &format,
                        downloaded,
                        total,
                    }
                });
                meter.reported(speed);
                meter.publish(progress);
                // Right after a drop the stream has not picked up yet: each
                // new try starts from the same bytes. What the retry said
                // stays until real data moves (`Meter::is_stalled`).
                if !meter.is_stalled() {
                    progress.set_detail(None);
                }
            }
            // Said under the frozen bar, or a wait of minutes looks like a hang.
            Line::Retry { attempt, reason } => {
                meter.retry();
                meter.publish(progress);
                progress.set_detail(Some(&format!(
                    "reconnecting ({attempt}): {}",
                    short_reason(&reason)
                )));
            }
            Line::File(path) => {
                file = Some(path);
                transferring = false;
                progress.set_detail(None);
            }
            Line::Postprocess { started, name } => {
                if started {
                    // The download is over; a merger or a converter may take
                    // its time. The cover's conversion is not that: it runs
                    // before the transfer.
                    if !runs_before_transfer(&name) {
                        transferring = false;
                    }
                    progress.set_detail(None);
                }
                last_step = started.then_some(name);
            }
            Line::Start(format) => {
                meter.started(&format);
                transferring = true;
                started_at = Instant::now();
                progress.set_detail(None);
            }
            Line::Other => {
                // A connection broke: aria2c opens another and goes on.
                if line.contains("Download aborted") {
                    progress.add_reconnect();
                }
                // aria2c reports on stdout, where yt-dlp's errors never are.
                if ["Exception:", "not complete"]
                    .iter()
                    .any(|part| line.contains(part))
                {
                    let mut kept: Vec<&str> = aria2.lines().collect();
                    kept.push(line.trim());
                    if kept.len() > 6 {
                        kept.remove(0);
                    }
                    aria2 = kept.join("\n");
                    aria2.push('\n');
                }
            }
        }
    }
    let status = child.wait().await.context("yt-dlp did not exit")?;
    if !status.success() {
        let failure = failed_with(&stderr, &aria2, meter.reading().downloaded > 0);
        if let Some(dropped) = last_step
            .as_deref()
            .and_then(Dropped::after)
            .filter(|_| request.embed)
        {
            bail!(EmbedFailed {
                message: format!("{}", failure.root_cause()),
                dropped,
            });
        }
        return Err(failure);
    }
    let file = file.context("yt-dlp finished without reporting the output file")?;
    // The final file has been moved out; drop the job's (now empty) folder.
    let request = request.clone();
    let _ = tokio::task::spawn_blocking(move || remove_partials(&request)).await;
    Ok(file)
}

/// The task that talks to aria2c's interface while yt-dlp runs.
struct Watch(tokio::task::JoinHandle<()>);

impl Drop for Watch {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Asks aria2c twice a second what it has, shows it, and ends aria2c once
/// its download has ended. With its interface on, aria2c waits for that
/// instead of leaving, and yt-dlp waits for aria2c.
async fn watch_aria2(endpoint: Endpoint, meter: Arc<Meter>, progress: ProgressHandle) {
    const STEADY: Duration = Duration::from_millis(500);
    const NEAR_THE_END: Duration = Duration::from_millis(200);
    let Ok(client) = aria2::client() else {
        return;
    };
    let mut period = STEADY;
    loop {
        tokio::time::sleep(period).await;
        // Not up yet, or gone: yt-dlp starts aria2c a moment after it starts
        // itself, and again for every retry and every stream of a merge.
        let Ok(active) = aria2::active(&client, &endpoint).await else {
            continue;
        };
        let Some(active) = active else {
            if let Ok(Some(ended)) = aria2::ended(&client, &endpoint).await {
                if ended == Ended::Complete {
                    meter.stream_ended();
                }
                end_aria2c(&client, &endpoint).await;
            }
            continue;
        };
        // The last piece: ask more often, so the end is seen at once.
        let near_the_end = active.completed
            + active.pieces.as_ref().map_or(0, |map| map.piece_length)
            >= active.total;
        period = if near_the_end { NEAR_THE_END } else { STEADY };
        meter.sample(Report::Rpc {
            gid: &active.gid,
            downloaded: active.completed,
            total: active.total,
        });
        meter.reported(Some(active.speed as f64));
        progress.set_pieces(active.pieces);
        progress.set_connections(active.connections);
        if let Ok(speeds) = aria2::connection_speeds(&client, &endpoint, &active.gid).await {
            progress.set_connection_speeds(speeds);
        }
        meter.publish(&progress);
    }
}

/// Ends aria2c once its download has ended. By a signal to its process where
/// `/proc` says which one it is: it leaves at once, with the code its download
/// earned. Else through its interface, which makes it pause three seconds
/// first.
async fn end_aria2c(client: &reqwest::Client, endpoint: &Endpoint) {
    if let Some(pid) = aria2::find_pid(endpoint) {
        if aria2::terminate(pid).await {
            return;
        }
    }
    let _ = aria2::shutdown(client, endpoint).await;
}

/// A stopped download is abandoned: delete its partial files (a paused one
/// keeps them so it can resume). They all live in the job's own folder
/// (`DownloadRequest::partial_dir`), so only that folder is removed: files
/// in the download folder itself are never touched. Windows can release
/// file handles a moment after the process tree is gone, so retry briefly.
/// Blocking: call it from a blocking task or thread.
pub fn remove_partials(request: &DownloadRequest) {
    let dir = request.partial_dir();
    for _ in 0..10 {
        match std::fs::remove_dir_all(&dir) {
            Ok(()) => break,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => break,
            Err(_) => std::thread::sleep(Duration::from_millis(300)),
        }
    }
    // Only succeeds once no other job has partial files left.
    if let Some(parts) = dir.parent() {
        let _ = std::fs::remove_dir(parts);
    }
}

/// Bytes in the job's partial folder: what a run has to show for itself,
/// however it ended.
async fn partial_bytes(dir: &Path) -> u64 {
    let mut bytes = 0;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(mut entries) = tokio::fs::read_dir(&dir).await else {
            continue;
        };
        while let Ok(Some(entry)) = entries.next_entry().await {
            let Ok(meta) = entry.metadata().await else {
                continue;
            };
            if meta.is_dir() {
                stack.push(entry.path());
            } else {
                let path = entry.path();
                // aria2c's partial file is as long as its farthest piece
                // already written; what is in it, its control file says.
                let mut control = path.as_os_str().to_os_string();
                control.push(".aria2");
                bytes += if path.extension().is_some_and(|ext| ext == "aria2") {
                    0
                } else {
                    aria2_completed(Path::new(&control))
                        .await
                        .unwrap_or(meta.len())
                };
            }
        }
    }
    bytes
}

/// Bytes of the pieces aria2c has, from the `.aria2` control file beside a
/// partial file. The file is big-endian: a version (1), an extension, the
/// length of an info hash (none for HTTP) and the hash, then the piece
/// length, the total length, the uploaded length, the length of a bitfield
/// and the bitfield, one bit per piece, the first piece in the first bit.
async fn aria2_completed(control: &Path) -> Option<u64> {
    aria2_done(&tokio::fs::read(control).await.ok()?)
}

fn aria2_done(control: &[u8]) -> Option<u64> {
    let be = |from: usize, width: usize| -> Option<u64> {
        let bytes = control.get(from..from + width)?;
        Some(
            bytes
                .iter()
                .fold(0, |value, byte| (value << 8) | u64::from(*byte)),
        )
    };
    if be(0, 2)? != 1 {
        return None;
    }
    let at = 10 + be(6, 4)? as usize;
    let piece = be(at, 4)?;
    let total = be(at + 4, 8)?;
    let bitfield = control.get(at + 24..at + 24 + be(at + 20, 4)? as usize)?;
    let mut done = 0;
    for (index, byte) in bitfield.iter().enumerate() {
        for bit in 0..8 {
            if byte & (0x80 >> bit) != 0 {
                let start = (index * 8 + bit) as u64 * piece;
                done += piece.min(total.saturating_sub(start));
            }
        }
    }
    Some(done)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request_in(dir: &std::path::Path, name: &str, kind: DownloadKind) -> DownloadRequest {
        DownloadRequest {
            url: "u".into(),
            title: "t".into(),
            kind,
            video_format: Some("137".into()),
            audio_format: Some("140".into()),
            name: name.into(),
            dir: dir.to_path_buf(),
            trim_start: None,
            trim_end: None,
            expected_size: 0,
            audio_language: None,
            embed: false,
        }
    }

    fn files_in(dir: &std::path::Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn an_embedded_cover_is_not_the_video() {
        // mp3 with a cover: the cover is the only "video" stream.
        let mp3 = r#"{"streams":[{"codec_type":"audio","duration":"600.0"},{"codec_type":"video","duration":"900.0","disposition":{"attached_pic":1}}]}"#;
        assert_eq!(shortfall(mp3), None);
        // mp4 with a cover that reports a longer duration than the video.
        let mp4 = r#"{"streams":[{"codec_type":"video","duration":"870.0","disposition":{"attached_pic":0}},{"codec_type":"audio","duration":"870.0"},{"codec_type":"video","duration":"990.0","disposition":{"attached_pic":1}}]}"#;
        assert_eq!(shortfall(mp4), None);
    }

    #[test]
    fn short_audio_is_found_from_ffprobe_json() {
        let probe = |video: &str, audio: &str| {
            format!(
                r#"{{"streams":[{{"codec_type":"video",{video}}},{{"codec_type":"audio",{audio}}}]}}"#
            )
        };
        // The Windows reproduction: audio 812.97 s against 870 s of video.
        let found = shortfall(&probe(
            r#""duration":"870.000000""#,
            r#""duration":"812.971995""#,
        ))
        .unwrap();
        assert!((found.gap() - 57.03).abs() < 0.01);
        // Encoder padding is not a cut.
        assert_eq!(
            shortfall(&probe(
                r#""duration":"870.000000""#,
                r#""duration":"870.009796""#
            )),
            None
        );
        assert_eq!(
            shortfall(&probe(r#""duration":"870.0""#, r#""duration":"869.5""#)),
            None
        );
        // mkv/webm: no per-stream duration, only the DURATION tag.
        let found = shortfall(&probe(
            r#""tags":{"DURATION":"00:14:30.000000000"}"#,
            r#""tags":{"DURATION":"00:14:00.500000000"}"#,
        ))
        .unwrap();
        assert!((found.gap() - 29.5).abs() < 0.001);
        // No audio (VIDEO), no video (MP3) or no lengths: nothing to compare.
        assert_eq!(
            shortfall(r#"{"streams":[{"codec_type":"video","duration":"870"}]}"#),
            None
        );
        assert_eq!(
            shortfall(r#"{"streams":[{"codec_type":"audio","duration":"812"}]}"#),
            None
        );
        assert_eq!(
            shortfall(&probe(r#""duration":"N/A""#, r#""duration":"N/A""#)),
            None
        );
        assert_eq!(shortfall("not json"), None);
    }

    #[test]
    fn remove_partials_deletes_only_the_jobs_folder() {
        let dir = tempfile::tempdir().unwrap();
        // Finished files that share the job's name must survive, whatever
        // their extension: a video `Song.mp4` next to an mp3 job `Song`.
        for file in ["Song.mp4", "Song.m4a", "Song.f137.mp4", "Song.final.mp4"] {
            std::fs::write(dir.path().join(file), b"x").unwrap();
        }
        let song = request_in(dir.path(), "Song", DownloadKind::Audio);
        let other = request_in(dir.path(), "Other", DownloadKind::Merged);
        for request in [&song, &other] {
            let parts = request.partial_dir();
            std::fs::create_dir_all(&parts).unwrap();
            std::fs::write(parts.join(format!("{}.m4a.part", request.name)), b"x").unwrap();
        }
        std::fs::write(song.partial_dir().join("Song.webm"), b"x").unwrap();

        remove_partials(&song);
        assert!(!song.partial_dir().exists());
        assert!(other.partial_dir().exists(), "another job's partials stay");
        assert_eq!(
            files_in(dir.path()),
            [
                ".ytd-parts",
                "Song.f137.mp4",
                "Song.final.mp4",
                "Song.m4a",
                "Song.mp4"
            ]
        );

        remove_partials(&other);
        assert_eq!(
            files_in(dir.path()),
            ["Song.f137.mp4", "Song.final.mp4", "Song.m4a", "Song.mp4"],
            "the empty parts folder goes too"
        );
        remove_partials(&other); // nothing left: no error, no change
    }

    #[test]
    fn parses_progress_lines() {
        assert_eq!(
            parse_line("[ytd] 1024 4096 NA 512.5 6 137"),
            Line::Progress {
                downloaded: 1024,
                total: Some(4096),
                estimated: false,
                speed: Some(512.5),
                eta: Some(6),
                format: "137".into(),
                exact: true
            }
        );
        // Estimate used when the exact total is unknown.
        assert_eq!(
            parse_line("[ytd] 10 NA 2000.0 NA NA 140"),
            Line::Progress {
                downloaded: 10,
                total: Some(2000),
                estimated: true,
                speed: None,
                eta: None,
                format: "140".into(),
                exact: true
            }
        );
        assert_eq!(
            parse_line("[ytd-pp] started Merger"),
            Line::Postprocess {
                started: true,
                name: "Merger".into()
            }
        );
        assert_eq!(
            parse_line("[ytd-file] C:\\out\\a b.mp4\r"),
            Line::File(PathBuf::from("C:\\out\\a b.mp4"))
        );
        assert_eq!(parse_line("[youtube] Extracting URL"), Line::Other);
    }

    #[test]
    fn aria2c_summaries_are_progress_lines() {
        assert_eq!(
            parse_line("[#c16313 2.2MiB/47MiB(4%) CN:4 DL:2.2MiB ETA:19s]"),
            Line::Progress {
                downloaded: 2306867,
                total: Some(49283072),
                estimated: false,
                speed: Some(2306867.0),
                eta: Some(19),
                format: "c16313".into(),
                exact: false
            }
        );
        // No time left until the speed settles.
        assert_eq!(
            parse_line("[#54229b 23MiB/32MiB(74%) CN:4 DL:12MiB]"),
            Line::Progress {
                downloaded: 24117248,
                total: Some(33554432),
                estimated: false,
                speed: Some(12582912.0),
                eta: None,
                format: "54229b".into(),
                exact: false
            }
        );
        assert_eq!(
            parse_line("[#a50f4b 512B/1.0KiB(50%) CN:1 DL:0B ETA:1m2s]"),
            Line::Progress {
                downloaded: 512,
                total: Some(1024),
                estimated: false,
                speed: Some(0.0),
                eta: Some(62),
                format: "a50f4b".into(),
                exact: false
            }
        );
        assert_eq!(aria2_eta("1h2m3s"), Some(3723));
        assert_eq!(aria2_eta("2d"), Some(172800));
        assert_eq!(aria2_eta("soon"), None);
        // Anything else in brackets is not a summary.
        assert_eq!(parse_line("[#x not a summary]"), Line::Other);
    }

    #[test]
    fn aria2c_says_why_a_stream_dropped() {
        let aria2 = "12/27 03:39:53 [ERROR] CUID#7 - Download aborted. URI=http://x/v\n\
                     Exception: [DownloadCommand.cc:234] errorCode=1 Got EOF from the server.\n\
                     12/27 03:39:53 [NOTICE] Download GID#214d8c9 not complete: ./v.mp4.part\n\
                     aria2 will resume download if the transfer is restarted.";
        let error = failed_with("ERROR: aria2c exited with code 1", aria2, false);
        assert_eq!(error.root_cause().to_string(), "Got EOF from the server.");
        assert!(
            error.downcast_ref::<ConnectionDropped>().is_some(),
            "a later run goes on from the pieces"
        );
        // A stall is a dropped connection too, with only its exception kept.
        let stall = "Exception: [AbstractCommand.cc:340] errorCode=2 Timeout.";
        assert!(
            failed_with("ERROR: aria2c exited with code 1", stall, false)
                .downcast_ref::<ConnectionDropped>()
                .is_some()
        );
        // A stream that was coming and stopped: whatever aria2c calls it,
        // the bytes say it was a drop.
        let stopped = "Exception: [SocketCore.cc:1019] errorCode=9 Some unlisted error.";
        assert!(
            failed_with("ERROR: aria2c exited with code 1", stopped, true)
                .downcast_ref::<ConnectionDropped>()
                .is_some()
        );
        assert!(
            failed_with("ERROR: aria2c exited with code 1", stopped, false)
                .downcast_ref::<ConnectionDropped>()
                .is_none()
        );
        // A TLS stream cut from outside.
        let cut = "Exception: [SocketCore.cc:1019] errorCode=1 Failed to receive data, cause: protocol error.";
        assert!(failed_with("ERROR: aria2c exited with code 1", cut, false)
            .downcast_ref::<ConnectionDropped>()
            .is_some());
        // The server's own refusal is not.
        let refused = failed_with(
            "ERROR: aria2c exited with code 1",
            "Exception: [Request.cc:100] errorCode=22 HTTP response header was bad or unexpected.",
            false,
        );
        assert_eq!(
            refused.root_cause().to_string(),
            "HTTP response header was bad or unexpected."
        );
        assert!(refused.downcast_ref::<ConnectionDropped>().is_none());
        // Nothing from aria2c: yt-dlp's own words.
        let plain = failed_with("ERROR: [youtube] x: Video unavailable", "", false);
        assert!(
            plain.root_cause().to_string().contains("Video unavailable"),
            "{plain}"
        );
    }

    /// An `.aria2` control file: 1 MiB pieces of a `total`-byte file.
    fn aria2_control(total: u64, bitfield: &[u8]) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&1u16.to_be_bytes());
        bytes.extend_from_slice(&0u32.to_be_bytes());
        bytes.extend_from_slice(&0u32.to_be_bytes());
        bytes.extend_from_slice(&1048576u32.to_be_bytes());
        bytes.extend_from_slice(&total.to_be_bytes());
        bytes.extend_from_slice(&0u64.to_be_bytes());
        bytes.extend_from_slice(&(bitfield.len() as u32).to_be_bytes());
        bytes.extend_from_slice(bitfield);
        bytes
    }

    #[test]
    fn aria2c_control_file_counts_its_pieces() {
        // 32 MiB as a killed download left it: the first three pieces.
        assert_eq!(
            aria2_done(&aria2_control(32 << 20, &[0b1110_0000, 0, 0, 0])),
            Some(3 << 20)
        );
        assert_eq!(
            aria2_done(&aria2_control(32 << 20, &[0xFF; 4])),
            Some(32 << 20)
        );
        // The last piece is a short one.
        assert_eq!(
            aria2_done(&aria2_control((2 << 20) + 500_000, &[0b1110_0000])),
            Some((2 << 20) + 500_000)
        );
        assert_eq!(aria2_done(&aria2_control(1024, &[])), Some(0));
        assert_eq!(aria2_done(&[]), None);
    }

    /// The partial file is as long as its farthest piece: what is in it is
    /// in the control file.
    #[tokio::test]
    async fn partial_bytes_read_aria2c_control_file() {
        let dir = tempfile::tempdir().unwrap();
        let part = dir.path().join("v.mp4.part");
        std::fs::File::create(&part)
            .unwrap()
            .set_len(32 << 20)
            .unwrap();
        assert_eq!(partial_bytes(dir.path()).await, 32 << 20);
        std::fs::write(
            dir.path().join("v.mp4.part.aria2"),
            aria2_control(32 << 20, &[0b1110_0000, 0, 0, 0]),
        )
        .unwrap();
        assert_eq!(partial_bytes(dir.path()).await, 3 << 20);
    }

    #[tokio::test]
    async fn a_file_as_the_folder_gets_a_clear_error() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("ytd");
        std::fs::write(&file, b"binary").unwrap();
        let tools = ToolPaths {
            ytdlp: dir.path().join("yt-dlp"),
            ffmpeg: dir.path().join("ffmpeg"),
            deno: None,
            cookies: None,
            ..ToolPaths::default()
        };
        let request = DownloadRequest {
            url: "https://example.com/v".into(),
            title: "clip".into(),
            kind: DownloadKind::Merged,
            video_format: None,
            audio_format: None,
            name: "clip".into(),
            dir: file.clone(),
            trim_start: None,
            trim_end: None,
            expected_size: 0,
            audio_language: None,
            embed: false,
        };
        let err = download(&tools, &request, &ProgressHandle::Hidden)
            .await
            .unwrap_err()
            .to_string();
        assert!(err.contains(&file.display().to_string()), "{err}");
        assert!(err.contains("is a file, not a folder"), "{err}");
        assert!(err.contains("--dir"), "{err}");
    }

    /// Writes an executable test script and waits until it can be run.
    ///
    /// On Linux, exec fails with ETXTBSY (os error 26) while any process
    /// holds the file open for writing. A test thread that forks a child
    /// while this one is writing the script hands that child a copy of the
    /// write descriptor until the child execs. So the script starts with a
    /// probe line, and it is run with `--ytd-test-probe` until exec works.
    /// Once one exec works, no write descriptor remains, and none can
    /// appear because the file is never opened for writing again.
    #[cfg(unix)]
    fn write_script(path: &std::path::Path, body: &str) {
        use std::os::unix::fs::PermissionsExt;
        let body = body
            .strip_prefix("#!/bin/sh\n")
            .expect("test scripts start with #!/bin/sh");
        std::fs::write(
            path,
            format!("#!/bin/sh\n[ \"$1\" = --ytd-test-probe ] && exit 0\n{body}"),
        )
        .unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
        for _ in 0..200 {
            match std::process::Command::new(path)
                .arg("--ytd-test-probe")
                .status()
            {
                Ok(status) => {
                    assert!(status.success(), "probe of {} failed", path.display());
                    return;
                }
                Err(err) if err.raw_os_error() == Some(26) => {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                Err(err) => panic!("cannot run {}: {err}", path.display()),
            }
        }
        panic!("{} stayed busy (ETXTBSY)", path.display());
    }

    /// Fake yt-dlp and ffprobe for the short-audio checks: each yt-dlp run
    /// writes the next audio length from `lengths` into `clip.mp4`, and
    /// ffprobe reports 870 s of video and that audio length.
    #[cfg(unix)]
    fn short_audio_fakes(lengths: &[&str]) -> (tempfile::TempDir, ToolPaths, DownloadRequest) {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out");
        let bin = dir.path().join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(dir.path().join("lengths"), lengths.join("\n") + "\n").unwrap();
        let root = dir.path().display();
        let ytdlp = dir.path().join("yt-dlp");
        write_script(
            &ytdlp,
            &format!(
                "#!/bin/sh\n\
                 n=$(cat '{root}/count' 2>/dev/null || echo 0); n=$((n+1)); echo $n > '{root}/count'\n\
                 mkdir -p '{root}/out'\n\
                 sed -n \"${{n}}p\" '{root}/lengths' > '{root}/out/clip.mp4'\n\
                 echo '[ytd-file] {root}/out/clip.mp4'\n"
            ),
        );
        let ffprobe = bin.join("ffprobe");
        write_script(
            &ffprobe,
            "#!/bin/sh\n\
             for a; do f=$a; done\n\
             printf '{\"streams\":[{\"codec_type\":\"video\",\"duration\":\"870\"},{\"codec_type\":\"audio\",\"duration\":\"%s\"}]}' \"$(cat \"$f\")\"\n",
        );
        let tools = ToolPaths {
            ytdlp,
            ffmpeg: bin.join("ffmpeg"),
            deno: None,
            cookies: None,
            ..ToolPaths::default()
        };
        let request = DownloadRequest {
            url: "https://example.com/v".into(),
            title: "clip".into(),
            kind: DownloadKind::Merged,
            video_format: None,
            audio_format: None,
            name: "clip".into(),
            dir: out,
            trim_start: Some(18.0),
            trim_end: None,
            expected_size: 0,
            audio_language: None,
            embed: false,
        };
        (dir, tools, request)
    }

    /// Two short results cut at different points fail the job and keep the
    /// longer one under the marked name only; trying again downloads anew.
    #[cfg(unix)]
    #[tokio::test]
    async fn short_audio_fails_then_a_retry_downloads_again() {
        let (_dir, tools, request) = short_audio_fakes(&["800", "820", "870"]);
        let progress = ProgressHandle::Hidden;
        let error = download(&tools, &request, &progress).await.unwrap_err();
        let final_file = request.dir.join("clip.mp4");
        let marked = request.dir.join("clip (short audio).mp4");
        assert!(
            format!("{error:#}").contains("clip (short audio).mp4"),
            "{error:#}"
        );
        assert!(
            !final_file.exists(),
            "a known-short file must not keep the final name"
        );
        assert_eq!(std::fs::read_to_string(&marked).unwrap().trim(), "820");
        // Retrying the job downloads again (third length: whole audio).
        assert_eq!(
            download(&tools, &request, &progress).await.unwrap(),
            final_file
        );
        assert!(!marked.exists());
    }

    /// A source whose own audio is shorter gives the same length twice: kept.
    #[cfg(unix)]
    #[tokio::test]
    async fn short_audio_that_repeats_is_the_source() {
        let (_dir, tools, request) = short_audio_fakes(&["850", "850.4"]);
        let file = download(&tools, &request, &ProgressHandle::Hidden)
            .await
            .unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap().trim(), "850.4");
        assert!(!request.dir.join("clip (short audio).mp4").exists());
    }

    /// A fake yt-dlp that floods stderr with more than a pipe buffer of
    /// bytes that are not UTF-8, reports a merge there, and then the file.
    /// The download must drain it all and finish (it used to hang).
    #[cfg(unix)]
    #[tokio::test]
    async fn non_utf8_stderr_does_not_hang_and_merging_shows() {
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("yt-dlp");
        write_script(
            &script,
            "#!/bin/sh\n\
             echo '[ytd-start] 18'\n\
             i=0; while [ $i -lt 3000 ]; do printf 'warn \\377\\376 legacy name %04d xxxxxxxxxxxxxxxxxxxx\\n' $i >&2; i=$((i+1)); done\n\
             echo '[ytd] 100 100 NA 50 0 18'\n\
             echo '[ytd-pp] started Merger' >&2\n\
             echo '[ytd-file] /tmp/out.mp4'\n",
        );
        let tools = ToolPaths {
            ytdlp: script,
            ffmpeg: dir.path().join("ffmpeg"),
            deno: None,
            cookies: None,
            ..ToolPaths::default()
        };
        let request = DownloadRequest {
            url: "https://example.com/v".into(),
            title: "clip".into(),
            kind: DownloadKind::Merged,
            video_format: None,
            audio_format: None,
            name: "clip".into(),
            dir: dir.path().join("out"),
            trim_start: None,
            trim_end: None,
            expected_size: 0,
            audio_language: None,
            embed: false,
        };
        let snapshot = std::sync::Arc::new(crate::progress::JobSnapshot::default());
        let progress = ProgressHandle::Gui(std::sync::Arc::clone(&snapshot));
        let file = tokio::time::timeout(
            Duration::from_secs(20),
            download(&tools, &request, &progress),
        )
        .await
        .expect("download hung")
        .unwrap();
        assert_eq!(file, PathBuf::from("/tmp/out.mp4"));
        assert_eq!(snapshot.status(), MERGING, "stderr postprocess line seen");
    }

    /// A fake yt-dlp in the shape of yt-dlp 2026.12.06's real output:
    /// ThumbnailsConvertor runs before the transfer, the embed steps after
    /// it. `fail_on` makes the run fail inside that step when its flag is
    /// passed; a run that finds the media already there prints no progress.
    #[cfg(unix)]
    fn embed_fake(
        fail_on: &str,
        fail_flag: &str,
    ) -> (tempfile::TempDir, ToolPaths, DownloadRequest) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().display();
        let script = dir.path().join("yt-dlp");
        write_script(
            &script,
            &format!(
                "#!/bin/sh\n\
                 echo \"$*\" >> '{root}/runs'\n\
                 echo '[ytd-start] 18'\n\
                 echo '[ytd-pp] started ThumbnailsConvertor' >&2\n\
                 echo '[ytd-pp] finished ThumbnailsConvertor' >&2\n\
                 if [ ! -e '{root}/have' ]; then echo '[ytd] 100 100 NA 50 0 18'; touch '{root}/have'; fi\n\
                 for a; do if [ \"$a\" = '{fail_flag}' ]; then\n\
                 [ '{fail_on}' = - ] || echo '[ytd-pp] started {fail_on}' >&2\n\
                 echo 'ERROR: Postprocessing: it broke' >&2; exit 1; fi; done\n\
                 echo '[ytd-file] /tmp/out.mp4'\n"
            ),
        );
        let tools = ToolPaths {
            ytdlp: script,
            ffmpeg: dir.path().join("ffmpeg"),
            deno: None,
            cookies: None,
            ..ToolPaths::default()
        };
        let request = DownloadRequest {
            url: "https://example.com/v".into(),
            title: "clip".into(),
            kind: DownloadKind::Merged,
            video_format: None,
            audio_format: None,
            name: "clip".into(),
            dir: dir.path().join("out"),
            trim_start: None,
            trim_end: None,
            expected_size: 0,
            audio_language: None,
            embed: true,
        };
        (dir, tools, request)
    }

    #[cfg(unix)]
    fn runs(dir: &tempfile::TempDir) -> Vec<String> {
        std::fs::read_to_string(dir.path().join("runs"))
            .unwrap()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// A failed cover: run again without it, keeping tags and chapters and
    /// the sizes shown, and end "saved without cover".
    #[cfg(unix)]
    #[tokio::test]
    async fn a_failed_cover_saves_the_file_without_it() {
        let (dir, tools, request) = embed_fake("EmbedThumbnail", "--embed-thumbnail");
        let snapshot = std::sync::Arc::new(crate::progress::JobSnapshot::default());
        let progress = ProgressHandle::Gui(std::sync::Arc::clone(&snapshot));
        let file = download(&tools, &request, &progress).await.unwrap();
        assert_eq!(file, PathBuf::from("/tmp/out.mp4"));
        assert_eq!(snapshot.note().as_deref(), Some(SAVED_WITHOUT_COVER));
        assert_eq!(
            snapshot.total.load(std::sync::atomic::Ordering::Relaxed),
            100
        );
        let runs = runs(&dir);
        assert_eq!(runs.len(), 2);
        assert!(!runs[1].contains("--embed-thumbnail"), "{}", runs[1]);
        assert!(runs[1].contains("--embed-metadata"), "{}", runs[1]);
    }

    /// Failed tags: run again with nothing embedded.
    #[cfg(unix)]
    #[tokio::test]
    async fn failed_tags_save_the_file_bare() {
        let (dir, tools, request) = embed_fake("Metadata", "--embed-metadata");
        let snapshot = std::sync::Arc::new(crate::progress::JobSnapshot::default());
        let progress = ProgressHandle::Gui(std::sync::Arc::clone(&snapshot));
        download(&tools, &request, &progress).await.unwrap();
        assert_eq!(snapshot.note().as_deref(), Some(SAVED_BARE));
        let runs = runs(&dir);
        assert_eq!(runs.len(), 2);
        assert!(!runs[1].contains("--embed-"), "{}", runs[1]);
    }

    /// A failure after ThumbnailsConvertor has finished, with no step
    /// running (a dropped connection during the transfer), is a plain
    /// failure, not an embed one.
    #[cfg(unix)]
    #[tokio::test]
    async fn a_failure_after_a_finished_embed_step_is_not_retried() {
        let (dir, tools, request) = embed_fake("-", "--embed-thumbnail");
        let error = download(&tools, &request, &ProgressHandle::Hidden)
            .await
            .unwrap_err();
        assert!(format!("{error:#}").contains("it broke"), "{error:#}");
        assert_eq!(runs(&dir).len(), 1);
    }

    /// A job queued without embedding is never retried.
    #[cfg(unix)]
    #[tokio::test]
    async fn a_job_without_embedding_is_not_retried() {
        let (dir, tools, mut request) = embed_fake("EmbedThumbnail", "--newline");
        request.embed = false;
        download(&tools, &request, &ProgressHandle::Hidden)
            .await
            .unwrap_err();
        assert_eq!(runs(&dir).len(), 1);
    }

    /// yt-dlp's last word on a stream it stopped reconnecting to.
    const GAVE_UP: [&str; 1] = [
        "ERROR: [download] Got error: (\"Connection broken: ConnectionResetError(104, 'Connection reset by peer')\", ConnectionResetError(104, 'Connection reset by peer')). Giving up after 20 retries",
    ];

    /// A fake yt-dlp that fails its first `failures` runs with the next line
    /// of `errors`, adding `grow` bytes to a file in the job's partial
    /// folder on each, and reports the file after them.
    #[cfg(unix)]
    fn flaky_fake(
        errors: &[&str],
        failures: usize,
        grow: usize,
    ) -> (tempfile::TempDir, ToolPaths, DownloadRequest) {
        let dir = tempfile::tempdir().unwrap();
        let request = DownloadRequest {
            url: "https://example.com/v".into(),
            title: "clip".into(),
            kind: DownloadKind::Merged,
            video_format: None,
            audio_format: None,
            name: "clip".into(),
            dir: dir.path().join("out"),
            trim_start: None,
            trim_end: None,
            expected_size: 0,
            audio_language: None,
            embed: false,
        };
        let parts = request.partial_dir();
        let parts = parts.display();
        let root = dir.path().display();
        let script = dir.path().join("yt-dlp");
        write_script(
            &script,
            &format!(
                "#!/bin/sh\n\
                 n=$(cat '{root}/count' 2>/dev/null || echo 0); n=$((n+1)); echo $n > '{root}/count'\n\
                 if [ $n -le {failures} ]; then\n\
                 i=0; while [ $i -lt {grow} ]; do printf x >> '{parts}/clip.f137.mp4.part'; i=$((i+1)); done\n\
                 sed -n \"$(( (n - 1) % {} + 1 ))p\" '{root}/errors' >&2\n\
                 exit 1\n\
                 fi\n\
                 echo '[ytd-file] /tmp/out.mp4'\n",
                errors.len()
            ),
        );
        mkdir(&request.partial_dir());
        std::fs::write(dir.path().join("errors"), errors.join("\n") + "\n").unwrap();
        let tools = ToolPaths {
            ytdlp: script,
            ffmpeg: dir.path().join("ffmpeg"),
            deno: None,
            cookies: None,
            ..ToolPaths::default()
        };
        (dir, tools, request)
    }

    #[cfg(unix)]
    fn mkdir(dir: &Path) {
        std::fs::create_dir_all(dir).unwrap();
    }

    /// `download_retrying` for a test, with nothing left out yet and a
    /// stream that may stay silent for an hour.
    async fn retrying(
        tools: &ToolPaths,
        request: &DownloadRequest,
        progress: &ProgressHandle,
        waits: &[u64],
    ) -> Result<PathBuf> {
        retrying_with_silence(tools, request, progress, waits, Duration::from_secs(3600)).await
    }

    /// [`retrying`] with the silent limit as given.
    async fn retrying_with_silence(
        tools: &ToolPaths,
        request: &DownloadRequest,
        progress: &ProgressHandle,
        waits: &[u64],
        silent: Duration,
    ) -> Result<PathBuf> {
        let mut dropped = None;
        download_retrying(tools, request, progress, waits, silent, &mut dropped).await
    }

    /// How many times a fake yt-dlp ran.
    #[cfg(unix)]
    fn count(dir: &tempfile::TempDir) -> usize {
        std::fs::read_to_string(dir.path().join("count"))
            .unwrap()
            .trim()
            .parse()
            .unwrap()
    }

    /// What yt-dlp 2026.12.12 prints when a stream keeps dropping, each
    /// seen on a server that cut the connection mid-file.
    #[test]
    fn a_dropped_connection_is_told_from_other_failures() {
        for dropped in [
            "ERROR: [download] Got error: (\"Connection broken: ConnectionResetError(104, 'Connection reset by peer')\", ConnectionResetError(104, 'Connection reset by peer')). Giving up after 10 retries",
            "ERROR: [download] Got error: HTTPConnectionPool(host='rr1.googlevideo.com', port=443): Read timed out.. Giving up after 10 retries",
            "ERROR: [download] Got error: 262144 bytes read, 47458304 more expected. Giving up after 10 retries",
            "ERROR: [generic] video: Unable to download webpage: ('Connection aborted.', RemoteDisconnected('Remote end closed connection without response')) (caused by TransportError(...))",
            "ERROR: [youtube] abc: Unable to download API page: HTTPSConnectionPool(host='www.youtube.com', port=443): Max retries exceeded with url: /youtubei/v1/player (Caused by NewConnectionError(': Failed to establish a new connection: [Errno -3] Temporary failure in name resolution'))",
            "ERROR: [download] Got error: HTTP Error 503: Service Unavailable. Giving up after 20 retries",
            "ERROR: [youtube] abc: Unable to download webpage: HTTP Error 524 (caused by <HTTPError 524: 'Server Error'>)",
        ] {
            assert!(is_connection_error(dropped), "{dropped}");
        }
        assert_eq!(short_reason("Read timed out"), "timed out");
        assert_eq!(
            short_reason("ConnectionResetError(104, 'Connection reset by peer')"),
            "connection reset"
        );
        assert_eq!(
            short_reason("262144 bytes read, 47458304 more expected"),
            "incomplete read"
        );
        assert_eq!(
            short_reason("Got error: something new. Giving up after 10 retries"),
            "connection dropped",
            "yt-dlp gave up on a stream: tried again whatever it was"
        );
        for other in [
            "ERROR: [youtube] abc: Private video. Sign in if you've been granted access to this video",
            "ERROR: [youtube] abc: Video unavailable",
            "ERROR: [youtube] abc: Sign in to confirm you're not a bot. Use --cookies-from-browser or --cookies for the authentication.",
            "ERROR: [youtube] abc: Unable to download webpage: HTTP Error 403: Forbidden",
            "ERROR: [youtube] abc: Unable to download webpage: HTTP Error 404: Not Found",
            "ERROR: [youtube] abc: Unable to download webpage: HTTP Error 429: Too Many Requests",
            "ERROR: [youtube] abc: Requested format is not available",
            "ERROR: Postprocessing: ffmpeg exited with code 1",
            "the trimmed file's audio stops 57 s before its video, at a different point on each try: the connection to YouTube likely dropped while ffmpeg re-encoded.",
        ] {
            assert!(!is_connection_error(other), "{other}");
        }
    }

    /// Two drops, then the file: yt-dlp runs a third time and gets there.
    #[cfg(unix)]
    #[tokio::test]
    async fn a_dropped_connection_is_picked_up_again() {
        let (dir, tools, request) = flaky_fake(&GAVE_UP, 2, 0);
        let snapshot = std::sync::Arc::new(crate::progress::JobSnapshot::default());
        let progress = ProgressHandle::Gui(std::sync::Arc::clone(&snapshot));
        let file = retrying(&tools, &request, &progress, &[0, 0, 0])
            .await
            .unwrap();
        assert_eq!(file, PathBuf::from("/tmp/out.mp4"));
        assert_eq!(count(&dir), 3);
        assert!(
            snapshot.detail().is_none(),
            "nothing is said once it is over"
        );
    }

    /// A dead connection: the tries run out, and the job fails with
    /// yt-dlp's reason and how long it went on.
    #[cfg(unix)]
    #[tokio::test]
    async fn no_new_bytes_gives_up_with_the_reason() {
        let (dir, tools, request) = flaky_fake(&GAVE_UP, 10, 0);
        let error = retrying(&tools, &request, &ProgressHandle::Hidden, &[0, 0])
            .await
            .unwrap_err();
        let text = format!("{error:#}");
        assert!(text.contains("Connection reset by peer"), "{text}");
        assert!(text.contains("3 tries in"), "{text}");
        assert!(text.contains("brought no more bytes"), "{text}");
        assert_eq!(count(&dir), 3);
    }

    /// A link that drops brings some bytes each time: those start the tries
    /// over, however many drops.
    #[cfg(unix)]
    #[tokio::test]
    async fn bytes_gained_start_the_tries_over() {
        let (dir, tools, request) = flaky_fake(&GAVE_UP, 5, 1024);
        let file = retrying(&tools, &request, &ProgressHandle::Hidden, &[0, 0])
            .await
            .unwrap();
        assert_eq!(file, PathBuf::from("/tmp/out.mp4"));
        assert_eq!(
            count(&dir),
            6,
            "two dry runs would have given up on the third"
        );
    }

    /// A video that is gone stays failed: only a dropped connection is
    /// tried again.
    #[cfg(unix)]
    #[tokio::test]
    async fn other_failures_are_not_tried_again() {
        let (dir, tools, request) = flaky_fake(&["ERROR: [youtube] abc: Private video"], 10, 0);
        let error = retrying(&tools, &request, &ProgressHandle::Hidden, &[0, 0])
            .await
            .unwrap_err();
        assert!(format!("{error:#}").contains("Private video"));
        assert_eq!(count(&dir), 1);
    }

    /// Pause while it waits: yt-dlp is not run again.
    #[cfg(unix)]
    #[tokio::test]
    async fn pausing_during_the_wait_stops_the_tries() {
        let (dir, tools, request) = flaky_fake(&GAVE_UP, 10, 0);
        let snapshot = std::sync::Arc::new(crate::progress::JobSnapshot::default());
        let progress = ProgressHandle::Gui(std::sync::Arc::clone(&snapshot));
        let pauser = {
            let snapshot = std::sync::Arc::clone(&snapshot);
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(300)).await;
                snapshot.set_paused(true);
            })
        };
        let download = retrying(&tools, &request, &progress, &[60]);
        let error = tokio::time::timeout(Duration::from_secs(5), download)
            .await
            .expect("the pause went unseen")
            .unwrap_err();
        assert!(crate::progress::is_pause_abort(&error));
        assert_eq!(count(&dir), 1);
        assert!(snapshot.detail().is_none(), "the wait's words go with it");
        pauser.await.unwrap();
    }

    /// Stop while it waits: the partial files go, as they do when yt-dlp is
    /// stopped mid-stream (it is not running to do it itself).
    #[cfg(unix)]
    #[tokio::test]
    async fn stopping_during_the_wait_removes_the_partial_files() {
        let (dir, tools, request) = flaky_fake(&GAVE_UP, 10, 1024);
        let snapshot = std::sync::Arc::new(crate::progress::JobSnapshot::default());
        let progress = ProgressHandle::Gui(std::sync::Arc::clone(&snapshot));
        let stopper = {
            let snapshot = std::sync::Arc::clone(&snapshot);
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(300)).await;
                snapshot.request_stop();
            })
        };
        let download = retrying(&tools, &request, &progress, &[60]);
        let error = tokio::time::timeout(Duration::from_secs(5), download)
            .await
            .expect("the stop went unseen")
            .unwrap_err();
        assert!(crate::progress::is_stopped(&error));
        assert_eq!(count(&dir), 1);
        assert!(
            !request.partial_dir().exists(),
            "the bytes the first run brought are gone"
        );
        stopper.await.unwrap();
    }

    /// A warning on the way is not what yt-dlp failed on.
    #[test]
    fn only_errors_say_what_failed() {
        let gone = "WARNING: [youtube] abc: unable to write thumbnail: The read operation timed out\nERROR: [youtube] abc: Private video\n";
        assert!(failed(gone).downcast_ref::<ConnectionDropped>().is_none());
        let dropped = "WARNING: [dashsegments] Fragment 5 ...\nERROR: [download] Got error: 0 bytes read, 1048576 more expected. Giving up after 20 retries\nERROR: fragment 6 not found, unable to continue\n";
        assert!(failed(dropped)
            .downcast_ref::<ConnectionDropped>()
            .is_some());
        assert_eq!(error_lines(dropped).lines().count(), 2);
    }

    /// A fake yt-dlp that prints `lines` and exits 0.
    #[cfg(unix)]
    fn scripted_fake(lines: &[&str]) -> (tempfile::TempDir, ToolPaths, DownloadRequest) {
        let dir = tempfile::tempdir().unwrap();
        let request = DownloadRequest {
            url: "https://example.com/v".into(),
            title: "clip".into(),
            kind: DownloadKind::Merged,
            video_format: None,
            audio_format: None,
            name: "clip".into(),
            dir: dir.path().join("out"),
            trim_start: None,
            trim_end: None,
            expected_size: 0,
            audio_language: None,
            embed: false,
        };
        let script = dir.path().join("yt-dlp");
        let echoes = lines
            .iter()
            .map(|line| format!("echo '{line}'"))
            .collect::<Vec<_>>()
            .join("\n");
        write_script(&script, &format!("#!/bin/sh\n{echoes}\n"));
        let tools = ToolPaths {
            ytdlp: script,
            ffmpeg: dir.path().join("ffmpeg"),
            deno: None,
            cookies: None,
            ..ToolPaths::default()
        };
        (dir, tools, request)
    }

    /// An HLS fragment that keeps failing restarts from nothing each try, so
    /// its progress never gets past the stall: what the retry says stays.
    #[cfg(unix)]
    #[tokio::test]
    async fn a_stalled_stream_keeps_saying_why() {
        const STALL: &str =
            "[download] Got error: 1048576 bytes read, 1048576 more expected. Retrying (1/20)...";
        const AGAIN: &str = "[ytd] 10000000 118000000 NA 20000000 5 1500";
        const STALL2: &str =
            "[download] Got error: 0 bytes read, 1048576 more expected. Retrying (2/20)...";
        let (_dir, tools, request) = scripted_fake(&[
            "[ytd-start] 1500",
            "[ytd] 11000000 118000000 NA 1000 10 1500",
            STALL,
            AGAIN,
            // The next try opens with the same bytes and the old average speed.
            "[ytd] 11001024 118000000 NA 27000000 4 1500",
            // A little arrives, then it drops again, as on a link that cuts
            // every connection short.
            "[ytd] 11064512 118000000 NA 27000000 4 1500",
            STALL2,
        ]);
        let snapshot = std::sync::Arc::new(crate::progress::JobSnapshot::default());
        let progress = ProgressHandle::Gui(std::sync::Arc::clone(&snapshot));
        retrying(&tools, &request, &progress, &[])
            .await
            .unwrap_err();
        assert_eq!(
            snapshot.detail().as_deref(),
            Some("reconnecting (2/20): incomplete read")
        );
        assert_eq!(
            snapshot.speed.load(std::sync::atomic::Ordering::Relaxed),
            0,
            "no speed while it is not really moving"
        );

        // More than a little: the stream is back, and nothing is said.
        let (_dir, tools, request) = scripted_fake(&[
            "[ytd-start] 1500",
            "[ytd] 11000000 118000000 NA 1000 10 1500",
            STALL,
            AGAIN,
            "[ytd] 12000000 118000000 NA 20000000 5 1500",
        ]);
        let snapshot = std::sync::Arc::new(crate::progress::JobSnapshot::default());
        let progress = ProgressHandle::Gui(std::sync::Arc::clone(&snapshot));
        retrying(&tools, &request, &progress, &[])
            .await
            .unwrap_err();
        assert!(snapshot.detail().is_none());
        assert_eq!(
            snapshot.speed.load(std::sync::atomic::Ordering::Relaxed),
            20000000
        );
    }

    /// The page is read again after a drop: yt-dlp makes one attempt on it
    /// itself, whatever `--retries` says.
    #[cfg(unix)]
    #[tokio::test]
    async fn the_page_is_read_again_after_a_drop() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().display();
        let script = dir.path().join("yt-dlp");
        write_script(
            &script,
            &format!(
                "#!/bin/sh\n\
                 n=$(cat '{root}/count' 2>/dev/null || echo 0); n=$((n+1)); echo $n > '{root}/count'\n\
                 if [ $n -le 2 ]; then echo 'ERROR: [youtube] abc: Unable to download webpage: (\"Connection aborted.\", RemoteDisconnected(\"Remote end closed connection without response\"))' >&2; exit 1; fi\n\
                 echo '{{\"id\":\"abc\",\"title\":\"Me at the zoo\",\"formats\":[{{\"format_id\":\"18\",\"ext\":\"mp4\",\"vcodec\":\"h264\",\"acodec\":\"mp4a.40.2\"}}]}}'\n"
            ),
        );
        let tools = ToolPaths {
            ytdlp: script,
            ffmpeg: dir.path().join("ffmpeg"),
            deno: None,
            cookies: None,
            ..ToolPaths::default()
        };
        let mut said = Vec::new();
        let info = fetch_info_waiting(&tools, "https://youtu.be/abc", &[0, 0], |note| {
            said.push(note)
        })
        .await
        .unwrap();
        assert_eq!(info.title, "Me at the zoo");
        assert_eq!(said.len(), 2);
        assert!(
            said[0].starts_with("connection aborted; reading the page again in 0 s"),
            "{said:?}"
        );
        assert_eq!(count(&dir), 3);
    }

    #[test]
    fn retry_line_parses() {
        assert_eq!(
            parse_line(
                "[download] Got error: (\"Connection broken: ConnectionResetError(104, 'Connection reset by peer')\", ConnectionResetError(104, 'Connection reset by peer')). Retrying (3/20)..."
            ),
            Line::Retry {
                attempt: "3/20".into(),
                reason: "(\"Connection broken: ConnectionResetError(104, 'Connection reset by peer')\", ConnectionResetError(104, 'Connection reset by peer'))".into(),
            }
        );
        let retry = Line::Retry {
            attempt: "3/20".into(),
            reason: String::new(),
        };
        assert_eq!(status_for(&retry, true), None);
        assert_eq!(status_for(&retry, false), None);
        // The last one, with no retry to come, is not a retry.
        assert_eq!(
            parse_line(
                "[download] Got error: 262144 bytes read, 47458304 more expected. Giving up after 10 retries"
            ),
            Line::Other
        );
    }

    #[test]
    fn embed_steps_show_as_embedding() {
        for name in ["EmbedThumbnail", "Metadata"] {
            let line = Line::Postprocess {
                started: true,
                name: name.into(),
            };
            assert_eq!(status_for(&line, true), Some(EMBEDDING), "{name}");
        }
        // Runs before the transfer: must not hide "downloading".
        let convert = Line::Postprocess {
            started: true,
            name: "ThumbnailsConvertor".into(),
        };
        assert_eq!(status_for(&convert, true), None);
    }

    #[test]
    fn start_marker_parses() {
        assert_eq!(
            parse_line("[ytd-start] 137+140"),
            Line::Start("137+140".into())
        );
        assert_eq!(parse_line("[ytd-start] mp4\r"), Line::Start("mp4".into()));
    }

    #[test]
    fn stays_starting_until_the_transfer_begins() {
        let progress = |downloaded| Line::Progress {
            downloaded,
            total: Some(100),
            estimated: false,
            speed: None,
            eta: None,
            format: "18".into(),
            exact: true,
        };
        let merger = Line::Postprocess {
            started: true,
            name: "Merger".into(),
        };
        // Extraction noise changes nothing; the marker starts the download;
        // later progress keeps it; the merge shows as merging.
        let lines = [
            Line::Other,
            Line::Start("18".into()),
            progress(10),
            progress(50),
            merger,
        ];
        let mut started = false;
        let mut seen = Vec::new();
        for line in &lines {
            let status = status_for(line, started);
            started |= status.is_some();
            seen.push(status);
        }
        assert_eq!(seen, [None, Some(DOWNLOADING), None, None, Some(MERGING)]);
        // Without the marker the first progress line starts it.
        assert_eq!(status_for(&progress(1), false), Some(DOWNLOADING));
        assert_eq!(
            status_for(
                &Line::Postprocess {
                    started: true,
                    name: "ExtractAudio".into()
                },
                true
            ),
            Some(CONVERTING)
        );
        assert_eq!(
            status_for(
                &Line::Postprocess {
                    started: false,
                    name: "Merger".into()
                },
                true
            ),
            None,
            "a finished postprocessor leaves the status alone"
        );
    }

    #[test]
    fn error_line_prefers_error_prefix() {
        let stderr = "WARNING: x\nERROR: [youtube] abc: Video unavailable\n\n";
        assert_eq!(error_line(stderr), "[youtube] abc: Video unavailable");
        assert_eq!(error_line("just this"), "just this");
        assert_eq!(error_line(""), "yt-dlp failed");
    }

    fn sample() -> VideoInfo {
        let json = r#"{
            "id": "x", "title": "T", "duration": 3725.4,
            "thumbnails": [
                {"url": "https://i.ytimg.com/vi/x/hqdefault.jpg?sqp=1", "width": 480},
                {"url": "https://i.ytimg.com/vi/x/maxresdefault.webp", "width": 1280},
                {"url": "https://i.ytimg.com/vi/x/default.jpg", "width": 120}
            ],
            "formats": [
                {"format_id": "sb0", "ext": "mhtml", "vcodec": "none", "acodec": "none"},
                {"format_id": "140", "ext": "m4a", "vcodec": "none", "acodec": "mp4a.40.2", "abr": 129.5, "filesize": 3000000, "language": "en"},
                {"format_id": "251", "ext": "webm", "vcodec": "none", "acodec": "opus", "abr": 140.0, "language": "en"},
                {"format_id": "137", "ext": "mp4", "vcodec": "avc1.640028", "acodec": "none", "height": 1080, "fps": 30},
                {"format_id": "299", "ext": "mp4", "vcodec": "avc1.64002a", "acodec": "none", "height": 1080, "fps": 60},
                {"format_id": "248", "ext": "webm", "vcodec": "vp9", "acodec": "none", "height": 1080},
                {"format_id": "18", "ext": "mp4", "vcodec": "avc1.42001E", "acodec": "mp4a.40.2", "height": 360, "language": "en"}
            ]
        }"#;
        serde_json::from_str(json).unwrap()
    }

    /// A video YouTube dubbed: its own track, two dubs (the German one at a
    /// higher bitrate), a descriptive track and the original as "stable volume".
    fn dubbed() -> VideoInfo {
        let json = r#"{
            "id": "d", "title": "D", "language": "en",
            "formats": [
                {"format_id": "137", "ext": "mp4", "vcodec": "avc1.640028", "acodec": "none", "height": 1080, "fps": 30, "language_preference": -1},
                {"format_id": "233", "ext": "m4a", "vcodec": "none", "acodec": "mp4a.40.2", "abr": 256.0, "language": "de", "language_preference": -1, "format_note": "German (dubbed)"},
                {"format_id": "234", "ext": "m4a", "vcodec": "none", "acodec": "mp4a.40.2", "abr": 48.0, "language": "ja", "language_preference": -1, "format_note": "Japanese"},
                {"format_id": "140", "ext": "m4a", "vcodec": "none", "acodec": "mp4a.40.2", "abr": 129.5, "language": "en", "language_preference": 10, "format_note": "medium, (original)"},
                {"format_id": "235", "ext": "m4a", "vcodec": "none", "acodec": "mp4a.40.2", "abr": 48.0, "language": "en.desc", "language_preference": -10, "format_note": "English descriptive"},
                {"format_id": "140-drc", "ext": "m4a", "vcodec": "none", "acodec": "mp4a.40.2", "abr": 129.5, "language": "en", "language_preference": 10, "format_note": "medium, (original), DRC"}
            ]
        }"#;
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn choices_follow_the_node_cli_rules() {
        let info = sample();
        let ids = |list: Vec<&Format>| list.iter().map(|f| f.format_id.clone()).collect::<Vec<_>>();
        assert_eq!(
            ids(info.video_choices(DownloadKind::Merged)),
            ["299", "137"]
        );
        assert_eq!(
            ids(info.video_choices(DownloadKind::Video)),
            ["299", "137", "248"]
        );
        assert_eq!(ids(info.video_choices(DownloadKind::Single)), ["18"]);
        assert_eq!(ids(info.audio_choices(DownloadKind::Merged)), ["140"]);
        assert_eq!(ids(info.audio_choices(DownloadKind::Audio)), ["251", "140"]);
    }

    #[test]
    fn labels_thumbnail_and_duration() {
        let info = sample();
        assert_eq!(info.format("299").unwrap().label(), "1080p60 · mp4 · avc1");
        assert_eq!(
            info.format("140").unwrap().label(),
            "130 kbps · m4a · mp4a · English · 2.86 MB"
        );
        assert_eq!(
            info.format("18").unwrap().label(),
            "360p · mp4 · avc1 · English"
        );
        assert_eq!(
            info.thumbnail_url().as_deref(),
            Some("https://i.ytimg.com/vi/x/hqdefault.jpg?sqp=1")
        );
        assert_eq!(info.duration_text(), "1:02:05");
        assert_eq!(info.sound_tracks(), ["English"]);
    }

    #[test]
    fn a_dubbed_video_offers_its_own_track_first_and_says_which_is_which() {
        let info = dubbed();
        let ids = |list: Vec<&Format>| list.iter().map(|f| f.format_id.clone()).collect::<Vec<_>>();
        // The original comes first whatever a dub's bitrate is; descriptive last.
        let order = ["140", "140-drc", "233", "234", "235"];
        assert_eq!(ids(info.audio_choices(DownloadKind::Audio)), order);
        assert_eq!(ids(info.audio_choices(DownloadKind::Merged)), order);
        assert_eq!(
            info.sound_tracks(),
            [
                "English (original)",
                "German (dubbed)",
                "Japanese",
                "English (descriptive)"
            ]
        );
        assert_eq!(
            info.format("233").unwrap().label(),
            "256 kbps · m4a · mp4a · German (dubbed)"
        );
        assert_eq!(
            info.format("140-drc").unwrap().label(),
            "130 kbps · m4a · mp4a · English (original) · stable volume"
        );
        assert_eq!(
            info.format("137").unwrap().track(),
            None,
            "no sound: no language"
        );
        assert_eq!(info.language_name().as_deref(), Some("English"));

        // The sound of what is queued.
        assert_eq!(
            info.sound_language(DownloadKind::Audio, None, Some("233"))
                .as_deref(),
            Some("de")
        );
        assert_eq!(
            info.sound_language(DownloadKind::Merged, Some("137"), Some("233"))
                .as_deref(),
            Some("de")
        );
        assert_eq!(
            info.sound_language(DownloadKind::Audio, None, None)
                .as_deref(),
            Some("en"),
            "the best stream is the original"
        );
        assert_eq!(
            info.sound_language(DownloadKind::Video, Some("137"), None),
            None
        );
        assert_eq!(
            info.sound_language(DownloadKind::Audio, None, Some("999")),
            None
        );
    }

    #[test]
    fn the_video_language_stands_in_when_no_stream_says() {
        let info: VideoInfo = serde_json::from_str(
            r#"{
                "id": "p", "title": "P", "language": "pt-BR",
                "formats": [
                    {"format_id": "137", "ext": "mp4", "vcodec": "avc1.640028", "acodec": "none", "height": 1080},
                    {"format_id": "140", "ext": "m4a", "vcodec": "none", "acodec": "mp4a.40.2", "abr": 129.5, "language": "  "}
                ]
            }"#,
        )
        .unwrap();
        assert!(info.sound_tracks().is_empty());
        assert!(info.format("140").unwrap().track().is_none());
        assert_eq!(
            info.language_name().as_deref(),
            Some("Brazilian Portuguese")
        );
        assert_eq!(
            info.sound_language(DownloadKind::Merged, Some("137"), Some("140"))
                .as_deref(),
            Some("pt-BR")
        );
        // Said by nobody: nothing is claimed.
        let mute: VideoInfo = serde_json::from_str(
            r#"{"formats": [{"format_id": "140", "ext": "m4a", "acodec": "mp4a.40.2"}]}"#,
        )
        .unwrap();
        assert!(mute.sound_tracks().is_empty());
        assert_eq!(mute.language_name(), None);
        assert_eq!(
            mute.sound_language(DownloadKind::Audio, None, Some("140")),
            None
        );
        assert_eq!(mute.format("140").unwrap().label(), "m4a · mp4a");
    }

    /// A fake yt-dlp for a split stream (aria2c's place is set, so ytd asks
    /// its interface): it says the stream began, brings a MiB when `bring`
    /// says, and then does what `tail` says. Its pid is kept, to see that
    /// ytd ended it, and how often it ran in `count`.
    #[cfg(unix)]
    fn split_fake(bring: bool, tail: &str) -> (tempfile::TempDir, ToolPaths, DownloadRequest) {
        let dir = tempfile::tempdir().unwrap();
        let request = request_in(&dir.path().join("out"), "clip", DownloadKind::Merged);
        let root = dir.path().display().to_string();
        let parts = request.partial_dir().display().to_string();
        let bring = if bring {
            format!(
                "head -c 1048576 /dev/zero | tr '\\0' x > '{parts}/clip.f137.mp4.part'\necho '[ytd] 1048576 104857600 NA 1000 10 137+140'\n"
            )
        } else {
            String::new()
        };
        let script = dir.path().join("yt-dlp");
        // As yt-dlp prints it with the cover on: the stream is announced,
        // then the cover is converted, then the transfer begins.
        write_script(
            &script,
            &format!(
                "#!/bin/sh\necho $$ > '{root}/pid'\n\
                 n=$(cat '{root}/count' 2>/dev/null || echo 0); n=$((n+1)); echo $n > '{root}/count'\n\
                 echo '[ytd-start] 137+140'\n\
                 echo '[ytd-pp] started ThumbnailsConvertor' >&2\n\
                 echo '[ThumbnailsConvertor] Converting thumbnail \"/tmp/x.webp\" to jpg'\n\
                 echo '[ytd-pp] finished ThumbnailsConvertor' >&2\n\
                 {bring}{tail}\n"
            ),
        );
        mkdir(&request.partial_dir());
        let tools = ToolPaths {
            ytdlp: script,
            ffmpeg: dir.path().join("ffmpeg"),
            deno: None,
            cookies: None,
            aria2c: Some(dir.path().join("aria2c")),
            connections: 4,
        };
        (dir, tools, request)
    }

    /// A connection that stays open and brings nothing, as aria2c had one
    /// for minutes on end: ytd ends the run, starts it again, and gives up
    /// with the reason when nothing ever comes.
    #[cfg(unix)]
    #[tokio::test]
    async fn a_silent_stream_is_started_again() {
        let (dir, tools, request) = split_fake(false, "exec sleep 600");
        let error = retrying_with_silence(
            &tools,
            &request,
            &ProgressHandle::Hidden,
            &[0, 0],
            Duration::from_secs(1),
        )
        .await
        .unwrap_err();
        let text = format!("{error:#}");
        assert!(
            text.contains("the connection brought nothing for 1 second"),
            "{text}"
        );
        assert!(text.contains("3 tries in"), "{text}");
        assert!(text.contains("brought no more bytes"), "{text}");
        assert_eq!(count(&dir), 3);
        // Nothing is left behind: each run ended with its silent process.
        let pid: i32 = std::fs::read_to_string(dir.path().join("pid"))
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        let alive = std::process::Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stderr(Stdio::null())
            .status()
            .unwrap()
            .success();
        assert!(!alive, "the silent process is gone");
    }

    /// Bytes that keep coming are not silence, however slow, and neither is
    /// the work that follows the download.
    #[cfg(unix)]
    #[tokio::test]
    async fn slow_bytes_and_the_merger_are_not_silence() {
        let (_dir, tools, request) = split_fake(
            true,
            "i=1; while [ $i -le 3 ]; do sleep 0.4; echo \"[ytd] $((i * 1048576)) 104857600 NA 1000 10 137+140\"; i=$((i+1)); done\necho '[ytd-file] /tmp/out.mp4'",
        );
        let file = retrying_with_silence(
            &tools,
            &request,
            &ProgressHandle::Hidden,
            &[],
            Duration::from_secs(1),
        )
        .await
        .unwrap();
        assert_eq!(file, PathBuf::from("/tmp/out.mp4"));

        let (_dir, tools, request) = split_fake(
            true,
            "echo '[ytd-pp] started Merger' >&2\nsleep 1.5\necho '[ytd-file] /tmp/out.mp4'",
        );
        let file = retrying_with_silence(
            &tools,
            &request,
            &ProgressHandle::Hidden,
            &[],
            Duration::from_secs(1),
        )
        .await
        .unwrap();
        assert_eq!(file, PathBuf::from("/tmp/out.mp4"));
    }
}
