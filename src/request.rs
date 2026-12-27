//! What the user asked for, and the yt-dlp arguments that produce it.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::aria2::Endpoint;
use crate::fsutil::{sanitize_file_name, title_slug};
use crate::tools::ToolPaths;
use crate::trim::TrimRange;

/// The four choices the Node CLI offered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum DownloadKind {
    /// Video and audio merged into one mp4 (recommended).
    Merged,
    /// Audio only, converted to mp3.
    Audio,
    /// Video only, no audio track.
    Video,
    /// One stream that already has both (often lower quality).
    Single,
}

impl DownloadKind {
    pub const ALL: [DownloadKind; 4] = [
        DownloadKind::Merged,
        DownloadKind::Audio,
        DownloadKind::Video,
        DownloadKind::Single,
    ];

    pub fn label(self) -> &'static str {
        match self {
            DownloadKind::Merged => "Recommended (merged mp4)",
            DownloadKind::Audio => "Audio only (mp3)",
            DownloadKind::Video => "Video only",
            DownloadKind::Single => "Single file (best available)",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            DownloadKind::Merged => "MP4",
            DownloadKind::Audio => "MP3",
            DownloadKind::Video => "VIDEO",
            DownloadKind::Single => "FILE",
        }
    }

    pub fn needs_video(self) -> bool {
        matches!(self, DownloadKind::Merged | DownloadKind::Video)
    }

    pub fn needs_audio(self) -> bool {
        matches!(self, DownloadKind::Merged | DownloadKind::Audio)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadRequest {
    pub url: String,
    pub title: String,
    pub kind: DownloadKind,
    /// yt-dlp format id of the video stream (`Single`: the combined stream).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video_format: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_format: Option<String>,
    /// The language of the sound (`en`, `pt-BR`), as yt-dlp told of it when
    /// the job was queued; the queue says it next to the kind. Jobs saved
    /// before it was kept know none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_language: Option<String>,
    /// File name without extension.
    pub name: String,
    pub dir: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trim_start: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trim_end: Option<f64>,
    /// Sum of the chosen streams' sizes, when yt-dlp knows them. Used as the
    /// bar's total while the second stream of a merge has not started yet.
    #[serde(default)]
    pub expected_size: u64,
    /// Add the cover, tags and chapters. Jobs saved before 4.1.12 have no
    /// such key and keep downloading bare files.
    #[serde(default)]
    pub embed: bool,
}

/// `<Title-Slug>-YYYY-MM-DD-HH-MM-SS`, the Node CLI's default name.
pub fn default_name(title: &str) -> String {
    let stamp = chrono::Local::now().format("%Y-%m-%d-%H-%M-%S");
    format!("{}-{stamp}", title_slug(title))
}

/// Accept a user-typed name with or without the final extension.
pub fn clean_name(raw: &str, ext: Option<&str>) -> String {
    let mut name = raw.trim();
    if let Some(ext) = ext {
        let suffix = format!(".{ext}");
        if name.len() > suffix.len() && name.to_ascii_lowercase().ends_with(&suffix) {
            name = &name[..name.len() - suffix.len()];
        }
    }
    sanitize_file_name(name)
}

impl DownloadRequest {
    pub fn trim(&self) -> TrimRange {
        TrimRange {
            start: self.trim_start,
            end: self.trim_end,
        }
    }

    /// yt-dlp `-f`. Falls back to sensible "best" selectors when no format
    /// was picked (CLI `get` without `--video`/`--audio`). An audio stream of
    /// a video with several tracks is asked for by its language
    /// ([`Self::stream_selector`]).
    pub fn format_selector(&self) -> String {
        let video = self.video_format.as_deref();
        let audio = self
            .audio_format
            .as_deref()
            .map(|id| Self::stream_selector(id, self.audio_language.as_deref()));
        let audio = audio.as_deref();
        match self.kind {
            DownloadKind::Merged => match (video, audio) {
                (Some(v), Some(a)) => format!("{v}+{a}"),
                (Some(v), None) => format!("{v}+ba[ext=m4a]/{v}+ba"),
                (None, Some(a)) => format!("bv*[ext=mp4]+{a}/bv*+{a}"),
                (None, None) => "bv*[ext=mp4]+ba[ext=m4a]/bv*+ba/b".to_string(),
            },
            DownloadKind::Audio => audio.unwrap_or("ba/b").to_string(),
            DownloadKind::Video => video.unwrap_or("bv*/b").to_string(),
            DownloadKind::Single => video.unwrap_or("b").to_string(),
        }
    }

    /// yt-dlp's words for stream `id`, whose language is known to be
    /// `language`. Where a video offers several tracks of one itag, yt-dlp
    /// numbers them as it lists them (`139-4`), and the list is made anew at
    /// every reading of the page: the number of a track can differ, or be
    /// gone, when the download starts. So such a track is asked for by its
    /// itag and language, and by its number only if nothing says a language
    /// then. A stream with a number of its own (`140`, `140-drc`) keeps it.
    pub fn stream_selector(id: &str, language: Option<&str>) -> String {
        let numbered = id.split_once('-').is_some_and(|(itag, track)| {
            itag.bytes().all(|b| b.is_ascii_digit()) && track.bytes().all(|b| b.is_ascii_digit())
        });
        match (numbered, language.map(str::trim).filter(|l| !l.is_empty())) {
            (true, Some(language)) => {
                let itag = id.split('-').next().unwrap_or_default();
                format!("bestaudio[format_id^={itag}-][language={language}]/{id}")
            }
            _ => id.to_string(),
        }
    }

    /// Final extension when the kind fixes it.
    pub fn fixed_ext(&self) -> Option<&'static str> {
        match self.kind {
            DownloadKind::Merged => Some("mp4"),
            DownloadKind::Audio => Some("mp3"),
            DownloadKind::Video | DownloadKind::Single => None,
        }
    }

    /// This job's own folder for everything yt-dlp writes before the final
    /// move: `.part` files, the streams of a merge, an mp3 job's source
    /// audio. Cleanup deletes this folder and nothing else, so a finished
    /// file in the download folder can never be mistaken for a leftover.
    ///
    /// Named by a short hash of the file name, not the name itself: the name
    /// already appears in every partial file's name, and repeating it would
    /// push long titles past Windows' 260-character path limit. The hash is
    /// stable across restarts (resume finds its files again), and the folder
    /// stays inside `.ytd-parts` whatever `name` holds (`..`, a separator,
    /// or an empty name from a damaged `jobs.json`).
    pub fn partial_dir(&self) -> PathBuf {
        use sha2::{Digest, Sha256};
        let digest = Sha256::digest(self.name.as_bytes());
        let folder: String = digest[..6].iter().map(|b| format!("{b:02x}")).collect();
        self.dir.join(PARTS_DIR).join(folder)
    }

    /// The cover goes only into mp4 and mp3: yt-dlp fails the job when asked
    /// to put one in webm. A trim gets no chapters, because the full video's
    /// chapter times are wrong in a clip, and `--embed-metadata` would add
    /// them on its own.
    ///
    /// What is left out is turned off explicitly, so a yt-dlp config file
    /// that embeds cannot bring it back.
    pub fn embed_args(&self, cover: bool) -> Vec<&'static str> {
        if !self.embed {
            return vec![
                "--no-embed-metadata",
                "--no-embed-chapters",
                "--no-embed-thumbnail",
                "--convert-thumbnails",
                "none",
            ];
        }
        let mut args = vec!["--embed-metadata"];
        args.push(if self.trim().is_set() {
            "--no-embed-chapters"
        } else {
            "--embed-chapters"
        });
        if cover && matches!(self.kind, DownloadKind::Merged | DownloadKind::Audio) {
            args.extend(["--embed-thumbnail", "--convert-thumbnails", "jpg"]);
        } else {
            args.extend(["--no-embed-thumbnail", "--convert-thumbnails", "none"]);
        }
        args
    }

    /// Every yt-dlp argument for this download, URL last.
    pub fn ytdlp_args(&self, tools: &ToolPaths) -> Vec<OsString> {
        self.ytdlp_args_with(tools, true)
    }

    /// [`Self::ytdlp_args`], leaving out the cover when `cover` is false
    /// (a retry after the cover could not be added).
    pub fn ytdlp_args_with(&self, tools: &ToolPaths, cover: bool) -> Vec<OsString> {
        self.ytdlp_args_for(tools, cover, None)
    }

    /// [`Self::ytdlp_args_with`], with aria2c's interface on at `rpc` for a
    /// split stream: ytd reads the exact counts, the pieces and each
    /// connection's speed there, and is the one to end aria2c.
    pub fn ytdlp_args_for(
        &self,
        tools: &ToolPaths,
        cover: bool,
        rpc: Option<&Endpoint>,
    ) -> Vec<OsString> {
        let mut args: Vec<OsString> = common_args(tools, &self.url);
        // A stream split over connections: aria2c fetches the https streams
        // and reports its progress in lines ytd reads. A trim is ffmpeg's,
        // which reads the stream itself.
        if let Some((aria2c, connections)) = tools.split().filter(|_| !self.trim().is_set()) {
            args.extend(aria2_args(&aria2c, connections, self.expected_size, rpc));
        }
        let mut home = OsString::from("home:");
        home.push(self.dir.as_os_str());
        let mut temp = OsString::from("temp:");
        temp.push(self.partial_dir().as_os_str());
        args.extend(
            [
                "--no-playlist",
                "--newline",
                "--progress",
                "--continue",
                "--no-mtime",
                // A stream that keeps dropping: yt-dlp reconnects on its own,
                // this often and sleeping ever longer (1 s, 2, 4, then at
                // most 10), before it gives the run up. Its default is 10
                // tries with almost no pause. A run that gives up anyway is
                // started again by `ytdlp::download`.
                "--retries",
                "20",
                "--fragment-retries",
                "20",
                "--retry-sleep",
                "http:exp=1:10",
                "--retry-sleep",
                "fragment:exp=1:10",
                // A fragment that will not come is not skipped. yt-dlp would
                // finish the file without it, and a later run, finding the
                // file there, would call the job done. Failed instead, the
                // run leaves its fragments, and the next one goes on from
                // that fragment.
                "--abort-on-unavailable-fragments",
                "--progress-template",
                "download:[ytd] %(progress.downloaded_bytes)s %(progress.total_bytes)s %(progress.total_bytes_estimate)s %(progress.speed)s %(progress.eta)s %(info.format_id)s",
                "--progress-template",
                "postprocess:[ytd-pp] %(progress.status)s %(progress.postprocessor)s",
                // Right before the transfer starts, after extraction and the
                // YouTube check. A trim (ffmpeg downloader) prints no
                // progress until it ends, so this is its only start signal.
                "--print",
                "before_dl:[ytd-start] %(format_id)s",
                "--print",
                "after_move:[ytd-file] %(filepath)s",
                // `--print` silences yt-dlp's other lines, among them
                // "[download] Got error: … Retrying (3/20)…", which tells that
                // the stream dropped and is being reconnected.
                "--no-quiet",
                "-f",
            ]
            .map(OsString::from),
        );
        args.push(self.format_selector().into());
        match self.kind {
            DownloadKind::Merged => {
                args.push("--merge-output-format".into());
                args.push("mp4".into());
            }
            DownloadKind::Audio => {
                args.extend(
                    ["-x", "--audio-format", "mp3", "--audio-quality", "0"].map(OsString::from),
                );
            }
            DownloadKind::Video | DownloadKind::Single => {}
        }
        if let Some(sections) = self.trim().sections_arg() {
            args.push("--download-sections".into());
            args.push(sections.into());
            args.push("--force-keyframes-at-cuts".into());
            // A trim streams both inputs through ffmpeg while it re-encodes,
            // which can take minutes: YouTube may reset the slowly read audio
            // connection, and without reconnecting ffmpeg ends the audio
            // there and exits 0 (audio short by tens of seconds).
            args.push("--downloader-args".into());
            args.push(trim_reconnect(tools).into());
        }
        args.extend(self.embed_args(cover).into_iter().map(OsString::from));
        // `-o` must stay relative: an absolute template makes yt-dlp ignore
        // both paths and write the partial files next to the final one.
        args.push("-P".into());
        args.push(home);
        args.push("-P".into());
        args.push(temp);
        args.push("-o".into());
        args.push(format!("{}.%(ext)s", self.name).into());
        args.push("--".into());
        args.push(self.url.clone().into());
        args
    }
}

/// Folder (inside the download folder) that holds each job's partial files.
pub const PARTS_DIR: &str = ".ytd-parts";

/// ffmpeg input options for a trimmed download (yt-dlp's `ffmpeg_i`, put
/// before each `-i`): resume a dropped connection where it stopped.
/// `-reconnect_on_network_error` (ffmpeg 4.4+) also retries a reconnect
/// that fails to connect; it is only passed to ytd's own ffmpeg, since an
/// older one exits on an option it does not know.
pub const TRIM_RECONNECT: &str =
    "ffmpeg_i:-reconnect 1 -reconnect_on_network_error 1 -reconnect_delay_max 5";

/// [`TRIM_RECONNECT`] for an ffmpeg that is not ytd's own (any version
/// since 3.0 has these).
pub const TRIM_RECONNECT_BASIC: &str = "ffmpeg_i:-reconnect 1 -reconnect_delay_max 5";

fn trim_reconnect(tools: &ToolPaths) -> &'static str {
    if tools.ffmpeg.starts_with(crate::config::tools_dir()) {
        TRIM_RECONNECT
    } else {
        TRIM_RECONNECT_BASIC
    }
}

/// YouTube's own hosts. The sign-in cookies are only passed for these.
pub fn is_youtube_url(url: &str) -> bool {
    let Ok(parsed) = reqwest::Url::parse(url) else {
        return false;
    };
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    ["youtube.com", "youtu.be", "youtube-nocookie.com"]
        .iter()
        .any(|domain| host == *domain || host.ends_with(&format!(".{domain}")))
}

/// Arguments every yt-dlp call for `url` gets: our ffmpeg and deno, UTF-8
/// output, and the YouTube sign-in when `url` is a YouTube link (other
/// sites never get the browser's cookies).
pub fn common_args(tools: &ToolPaths, url: &str) -> Vec<OsString> {
    let mut args: Vec<OsString> = vec![
        "--encoding".into(),
        "utf-8".into(),
        "--no-colors".into(),
        "--ffmpeg-location".into(),
        tools.ffmpeg_dir().into_os_string(),
    ];
    if let Some(deno) = &tools.deno {
        let mut runtime = OsString::from("deno:");
        runtime.push(deno.as_os_str());
        args.push("--js-runtimes".into());
        args.push(runtime);
    }
    if let Some(cookies) = tools.cookies.as_ref().filter(|_| is_youtube_url(url)) {
        args.extend(cookies.args());
    }
    args
}

/// About how large one request to the video server is when a stream is
/// split. YouTube answers a request at full speed for a moment and then
/// slowly, so short requests keep their speed.
const ARIA2_REQUEST: u64 = 4 * 1024 * 1024;
/// aria2c's splits for a stream whose size is unknown.
const ARIA2_DEFAULT_SPLITS: u64 = 16;
const ARIA2_MAX_SPLITS: u64 = 1024;

/// yt-dlp's arguments for fetching the https streams with `aria2c`:
/// `connections` at a time, each request about [`ARIA2_REQUEST`] (a small
/// file gets fewer splits), a dropped connection tried again after 2 s and
/// the stream given up after 20 tries, and its progress printed once a
/// second. What is in the partial file is written down each second too,
/// since a pause kills the processes: a later run then goes on from at most
/// a second back. yt-dlp's own arguments for aria2c come first, so these
/// win. With `rpc`, aria2c's interface is turned on as well (see
/// [`crate::aria2`]).
pub fn aria2_args(
    aria2c: &Path,
    connections: u8,
    size: u64,
    rpc: Option<&Endpoint>,
) -> Vec<OsString> {
    let connections = u64::from(connections.max(2));
    let splits = if size == 0 {
        ARIA2_DEFAULT_SPLITS
    } else {
        size.div_ceil(ARIA2_REQUEST)
            .clamp(connections, ARIA2_MAX_SPLITS)
    };
    // yt-dlp names the downloader per protocol: both keys, for a plain
    // http stream too.
    let mut args: Vec<OsString> = Vec::new();
    for scheme in ["https", "http"] {
        let mut downloader = OsString::from(format!("{scheme}:"));
        downloader.push(aria2c.as_os_str());
        args.push("--downloader".into());
        args.push(downloader);
    }
    let mut options = format!(
        "aria2c:-x {connections} -s {splits} -k 1M --summary-interval=1 \
         --console-log-level=notice --max-tries=20 --retry-wait=2 \
         --connect-timeout=15 --timeout=30 --auto-save-interval=1"
    );
    if let Some(rpc) = rpc {
        options.push(' ');
        options.push_str(&rpc.options());
    }
    args.push("--downloader-args".into());
    args.push(options.into());
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tools() -> ToolPaths {
        ToolPaths {
            ytdlp: PathBuf::from("/t/yt-dlp"),
            ffmpeg: PathBuf::from("/t/bin/ffmpeg"),
            deno: Some(PathBuf::from("/t/deno")),
            cookies: None,
            ..ToolPaths::default()
        }
    }

    fn request(kind: DownloadKind) -> DownloadRequest {
        DownloadRequest {
            url: "https://www.youtube.com/watch?v=jNQXAC9IVRw".into(),
            title: "Me at the zoo".into(),
            kind,
            video_format: Some("137".into()),
            audio_format: Some("140".into()),
            name: "zoo".into(),
            dir: PathBuf::from("/out"),
            trim_start: None,
            trim_end: None,
            expected_size: 0,
            audio_language: None,
            embed: false,
        }
    }

    fn strings(args: &[OsString]) -> Vec<String> {
        args.iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn selectors_per_kind() {
        assert_eq!(request(DownloadKind::Merged).format_selector(), "137+140");
        assert_eq!(request(DownloadKind::Audio).format_selector(), "140");
        assert_eq!(request(DownloadKind::Video).format_selector(), "137");
        let mut best = request(DownloadKind::Merged);
        best.video_format = None;
        best.audio_format = None;
        assert_eq!(best.format_selector(), "bv*[ext=mp4]+ba[ext=m4a]/bv*+ba/b");
    }

    #[test]
    fn a_numbered_track_is_asked_for_by_its_language() {
        let selector = DownloadRequest::stream_selector;
        assert_eq!(
            selector("139-4", Some("de")),
            "bestaudio[format_id^=139-][language=de]/139-4"
        );
        assert_eq!(
            selector("251-23", Some(" en-US ")),
            "bestaudio[format_id^=251-][language=en-US]/251-23"
        );
        assert_eq!(
            selector("235-0", Some("en.desc")),
            "bestaudio[format_id^=235-][language=en.desc]/235-0"
        );
        // A stream with a number of its own keeps it, said language or not:
        // seen at every reading of the page.
        assert_eq!(selector("140", Some("en")), "140");
        assert_eq!(selector("140-drc", Some("en")), "140-drc");
        assert_eq!(selector("bv*", None), "bv*");
        // Nothing said of the language: the number is all there is.
        assert_eq!(selector("139-4", None), "139-4");
        assert_eq!(selector("139-4", Some("  ")), "139-4");

        let mut dubbed = request(DownloadKind::Merged);
        dubbed.audio_format = Some("139-4".into());
        dubbed.audio_language = Some("de".into());
        assert_eq!(
            dubbed.format_selector(),
            "137+bestaudio[format_id^=139-][language=de]/139-4"
        );
        dubbed.kind = DownloadKind::Audio;
        assert_eq!(
            dubbed.format_selector(),
            "bestaudio[format_id^=139-][language=de]/139-4"
        );
    }

    #[test]
    fn merged_args_include_tools_merge_and_url_last() {
        let args = strings(&request(DownloadKind::Merged).ytdlp_args(&tools()));
        let joined = args.join(" ");
        assert!(joined.contains("--merge-output-format mp4"));
        assert!(joined.contains("--js-runtimes deno:"));
        assert!(
            args.iter().any(|a| a.ends_with("bin")),
            "ffmpeg folder, not the exe"
        );
        assert_eq!(
            args.last().unwrap(),
            "https://www.youtube.com/watch?v=jNQXAC9IVRw"
        );
        assert_eq!(
            args[args.len() - 2],
            "--",
            "a URL can never be read as an option"
        );
        assert!(!joined.contains("--download-sections"));
    }

    #[test]
    fn yt_dlp_is_told_to_keep_reconnecting() {
        for kind in DownloadKind::ALL {
            let joined = strings(&request(kind).ytdlp_args(&tools())).join(" ");
            assert!(
                joined.contains("--retries 20 --fragment-retries 20"),
                "{kind:?}: {joined}"
            );
            assert!(
                joined.contains("--retry-sleep http:exp=1:10 --retry-sleep fragment:exp=1:10"),
                "{kind:?}: {joined}"
            );
            assert!(
                joined.contains("--abort-on-unavailable-fragments"),
                "a missing fragment fails the run, it does not leave a hole: {kind:?}"
            );
        }
    }

    /// `--print` silences the rest of yt-dlp's output, the "Retrying (3/20)"
    /// lines included: they are asked back.
    #[test]
    fn yt_dlp_still_speaks_beside_the_prints() {
        let args = strings(&request(DownloadKind::Merged).ytdlp_args(&tools()));
        let last = |flag: &str| args.iter().rposition(|a| a == flag).unwrap();
        assert!(last("--no-quiet") > last("--print"), "{args:?}");
    }

    #[test]
    fn sign_in_is_passed_to_youtube_only() {
        let mut with_cookies = tools();
        let youtube = "https://www.youtube.com/watch?v=x";
        assert!(!strings(&common_args(&with_cookies, youtube))
            .join(" ")
            .contains("--cookies"));
        with_cookies.cookies = Some(crate::cookies::CookieSource::Browser {
            browser: "firefox".into(),
        });
        let joined = strings(&request(DownloadKind::Merged).ytdlp_args(&with_cookies)).join(" ");
        assert!(joined.contains("--cookies-from-browser firefox"));
        for other in [
            "https://vimeo.com/1",
            "https://notyoutube.com/watch?v=x",
            "https://youtube.com.evil.example/watch?v=x",
            "not a url",
        ] {
            let joined = strings(&common_args(&with_cookies, other)).join(" ");
            assert!(!joined.contains("--cookies"), "{other}");
        }
    }

    #[test]
    fn youtube_hosts() {
        assert!(is_youtube_url("https://youtu.be/x"));
        assert!(is_youtube_url("https://music.youtube.com/watch?v=x"));
        assert!(is_youtube_url("https://m.YouTube.com./watch?v=x"));
        assert!(is_youtube_url("https://www.youtube-nocookie.com/embed/x"));
        assert!(!is_youtube_url("https://fakeyoutube.com/x"));
    }

    #[test]
    fn partial_files_go_to_the_jobs_own_folder() {
        let req = request(DownloadKind::Merged);
        let parts = req.partial_dir();
        assert_eq!(
            parts.parent().unwrap(),
            PathBuf::from("/out").join(".ytd-parts")
        );
        assert_eq!(
            parts,
            req.clone().partial_dir(),
            "stable, so resume finds it"
        );
        let args = strings(&req.ytdlp_args(&tools()));
        let at = |flag: &str| args.iter().position(|a| a == flag).unwrap();
        assert_eq!(args[at("-o") + 1], "zoo.%(ext)s", "relative, so -P applies");
        let paths: Vec<&String> = args
            .iter()
            .enumerate()
            .filter(|(i, _)| *i > 0 && args[i - 1] == "-P")
            .map(|(_, a)| a)
            .collect();
        assert_eq!(paths.len(), 2);
        assert!(paths[0].starts_with("home:") && paths[0].ends_with("out"));
        assert_eq!(*paths[1], format!("temp:{}", parts.display()));
    }

    #[test]
    fn a_split_stream_goes_through_aria2c() {
        let mut split = tools();
        split.aria2c = Some(PathBuf::from("/t/aria2c"));
        split.connections = 4;
        // No size known: a fixed number of splits.
        let args = strings(&request(DownloadKind::Merged).ytdlp_args(&split));
        let joined = args.join(" ");
        assert!(
            joined.contains(
                "--downloader https:/t/aria2c --downloader http:/t/aria2c \
                 --downloader-args aria2c:-x 4 -s 16 -k 1M "
            ),
            "{joined}"
        );
        assert!(joined.contains("--summary-interval=1"), "{joined}");
        // 33 MiB in requests of about 4 MiB: 9 splits, of which 4 at a time.
        let mut sized = request(DownloadKind::Merged);
        sized.expected_size = 33 * 1024 * 1024;
        let plain = "aria2c:-x 4 -s 9 -k 1M --summary-interval=1 --console-log-level=notice --max-tries=20 --retry-wait=2 --connect-timeout=15 --timeout=30 --auto-save-interval=1";
        assert_eq!(
            aria2_args(Path::new("/t/aria2c"), 4, sized.expected_size, None)[5],
            plain
        );
        // The interface on: the same, and where aria2c will be listening.
        let rpc = Endpoint::at(6801, "s3cret");
        let with_rpc = aria2_args(Path::new("/t/aria2c"), 4, sized.expected_size, Some(&rpc))[5]
            .to_string_lossy()
            .into_owned();
        assert_eq!(
            with_rpc,
            format!("{plain} --enable-rpc --rpc-listen-all=false --rpc-listen-port=6801 --rpc-secret=s3cret")
        );
        // Never fewer splits than connections, and a cap for a huge file.
        let huge = 1024 * 1024 * 1024 * 1024;
        assert!(aria2_args(Path::new("/a"), 8, 1024 * 1024, None)[5]
            .to_string_lossy()
            .contains("-x 8 -s 8 "));
        assert!(aria2_args(Path::new("/a"), 8, huge, None)[5]
            .to_string_lossy()
            .contains("-s 1024 "));
        // One connection, or no aria2c: yt-dlp's own downloader.
        for tools in [
            tools(),
            ToolPaths {
                connections: 1,
                ..split.clone()
            },
        ] {
            let joined = strings(&request(DownloadKind::Merged).ytdlp_args(&tools)).join(" ");
            assert!(!joined.contains("aria2c"), "{joined}");
        }
        // A trim is ffmpeg's, reading the stream itself.
        let mut trimmed = request(DownloadKind::Merged);
        trimmed.trim_start = Some(3.0);
        let joined = strings(&trimmed.ytdlp_args(&split)).join(" ");
        assert!(!joined.contains("aria2c"), "{joined}");
        assert!(joined.contains("--downloader-args"), "{joined}");
    }

    #[test]
    fn partial_folder_has_a_fixed_short_name_whatever_the_job_name() {
        let mut long = request(DownloadKind::Merged);
        long.name = "x".repeat(150);
        let mut other = long.clone();
        other.name = "y".repeat(150);
        let parts = PathBuf::from("/out").join(".ytd-parts");
        for req in [&long, &other] {
            let dir = req.partial_dir();
            assert_eq!(dir.parent().unwrap(), parts);
            assert_eq!(dir.file_name().unwrap().len(), 12);
        }
        assert_ne!(long.partial_dir(), other.partial_dir());
        for bad in ["..", ".", "", "a/../..", "/abs"] {
            let mut req = request(DownloadKind::Merged);
            req.name = bad.into();
            assert_eq!(req.partial_dir().parent().unwrap(), parts, "{bad:?}");
        }
    }

    #[test]
    fn audio_and_trim_args() {
        let mut req = request(DownloadKind::Audio);
        req.trim_start = Some(3.0);
        req.trim_end = Some(10.0);
        let joined = strings(&req.ytdlp_args(&tools())).join(" ");
        assert!(joined.contains("-x --audio-format mp3"));
        assert!(joined.contains("--download-sections *3-10 --force-keyframes-at-cuts"));
        // An ffmpeg that is not ytd's own gets the options every version has.
        assert!(joined.contains(&format!("--downloader-args {TRIM_RECONNECT_BASIC}")));
        let mut own = tools();
        own.ffmpeg = crate::config::tools_dir().join("ffmpeg");
        let joined = strings(&req.ytdlp_args(&own)).join(" ");
        assert!(joined.contains(&format!("--downloader-args {TRIM_RECONNECT}")));
        assert!(
            joined.contains("--print before_dl:[ytd-start] %(format_id)s"),
            "trims need the start marker"
        );
    }

    #[test]
    fn embed_flags_per_kind_and_trim() {
        for kind in DownloadKind::ALL {
            let req = request(kind);
            assert_eq!(
                req.embed_args(true),
                [
                    "--no-embed-metadata",
                    "--no-embed-chapters",
                    "--no-embed-thumbnail",
                    "--convert-thumbnails",
                    "none"
                ],
                "off by default, explicitly: {kind:?}"
            );
            let mut on = req.clone();
            on.embed = true;
            let joined = strings(&on.ytdlp_args(&tools())).join(" ");
            assert!(
                joined.contains("--embed-metadata --embed-chapters"),
                "{kind:?}"
            );
            let cover = matches!(kind, DownloadKind::Merged | DownloadKind::Audio);
            assert_eq!(
                joined.contains("--embed-thumbnail --convert-thumbnails jpg"),
                cover,
                "{kind:?}"
            );
            on.trim_start = Some(3.0);
            on.trim_end = Some(10.0);
            let without_cover = on.embed_args(false);
            assert!(without_cover.contains(&"--embed-metadata"), "{kind:?}");
            assert!(!without_cover.contains(&"--embed-thumbnail"), "{kind:?}");
            assert!(without_cover.contains(&"--no-embed-thumbnail"), "{kind:?}");
            let args = on.embed_args(true);
            assert!(args.contains(&"--no-embed-chapters"), "{kind:?}");
            assert!(!args.contains(&"--embed-chapters"), "{kind:?}");
        }
    }

    #[test]
    fn jobs_saved_before_embed_stay_bare() {
        let mut json = serde_json::to_value(request(DownloadKind::Merged)).unwrap();
        json.as_object_mut().unwrap().remove("embed");
        let old: DownloadRequest = serde_json::from_value(json).unwrap();
        assert!(!old.embed);
    }

    #[test]
    fn names() {
        assert_eq!(clean_name("clip.mp4", Some("mp4")), "clip");
        assert_eq!(clean_name("clip.MP4", Some("mp4")), "clip");
        assert_eq!(clean_name("clip.mp3", Some("mp4")), "clip.mp3");
        assert_eq!(clean_name("../x", None), "-x");
        assert!(default_name("Me at the zoo").starts_with("Me-at-the-zoo-20"));
        // A Russian title used to come out as dashes.
        assert!(default_name("Суп с грибами").starts_with("Суп-с-грибами-20"));
        assert_eq!(clean_name("Клип.mp4", Some("mp4")), "Клип");
    }

    #[test]
    fn request_round_trips_as_json() {
        let req = request(DownloadKind::Merged);
        let json = serde_json::to_string(&req).unwrap();
        assert!(json.contains("\"kind\":\"merged\""));
        assert!(
            !json.contains("audioLanguage"),
            "nothing said: nothing saved"
        );
        let back: DownloadRequest = serde_json::from_str(&json).unwrap();
        assert_eq!(back, req);
        let mut req = request(DownloadKind::Audio);
        req.audio_language = Some("pt-BR".into());
        let json = serde_json::to_string(&req).unwrap();
        assert!(json.contains("\"audioLanguage\":\"pt-BR\""), "{json}");
        let back: DownloadRequest = serde_json::from_str(&json).unwrap();
        assert_eq!(back, req);
    }

    #[test]
    fn jobs_saved_before_the_language_was_kept_know_none() {
        let mut json = serde_json::to_value(request(DownloadKind::Audio)).unwrap();
        json.as_object_mut()
            .unwrap()
            .insert("audioLanguage".into(), serde_json::json!("de"));
        json.as_object_mut().unwrap().remove("audioLanguage");
        let old: DownloadRequest = serde_json::from_value(json).unwrap();
        assert_eq!(old.audio_language, None);
    }
}
