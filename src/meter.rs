//! The speed and the time left of a whole job, measured from the bytes that
//! arrive, not taken from a downloader's word.
//!
//! A downloader reports the stream it is on: aria2c its instant speed, rounded,
//! yt-dlp its own average. Neither knows the job (a merge is two streams), and
//! on a link that throttles every request after a moment, or drops every few
//! MiB, a moment says little about the download. So every byte count that
//! arrives is a sample here, and the speed is the bytes of the last
//! [`WINDOW`], divided by that time minus the gaps between two streams.

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use crate::progress::ProgressHandle;

/// How far back the speed is measured.
pub const WINDOW: Duration = Duration::from_secs(20);
/// Less time than this between the samples, and the downloader's own speed is
/// shown: the first seconds of a download.
const MIN_SPAN: Duration = Duration::from_secs(2);
/// Samples kept: the window, and the old ones it is measured against.
const KEPT: Duration = Duration::from_secs(60);
/// A stream ended and the next has not begun (yt-dlp moves from video to
/// audio): no bytes arrive, which says nothing about the link, so the speed
/// stands until then. Longer than this, it is a stall like any other.
const GAP_MAX: Duration = Duration::from_secs(15);
/// Nothing arrived for this long: the standstill counts, the speed is
/// measured at now instead of at the last sample.
const STALE: Duration = Duration::from_millis(1500);
/// How long a downloader's own speed stands in for a window.
const REPORTED_FRESH: Duration = Duration::from_secs(5);
/// Bytes gained after a drop before the stream counts as moving again.
const RESUMED_BYTES: u64 = 512 * 1024;

/// What a downloader said about a stream.
#[derive(Clone, Copy, Debug)]
pub enum Report<'a> {
    /// yt-dlp's progress line: exact, and it names the format.
    Line {
        format: &'a str,
        downloaded: u64,
        total: Option<u64>,
        estimated: bool,
    },
    /// aria2c's summary line once a second: rounded, and named by its id for
    /// the download.
    Summary {
        gid: &'a str,
        downloaded: u64,
        total: Option<u64>,
    },
    /// aria2c's interface: exact, and named by its id for the download.
    Rpc {
        gid: &'a str,
        downloaded: u64,
        total: u64,
    },
}

/// What the job has to show.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    pub downloaded: u64,
    pub total: u64,
    /// `total` is a running estimate, shown with a `~`.
    pub estimated: bool,
    /// Bytes a second over the window; `None` while the stream is down or
    /// when there is nothing to go by.
    pub speed: Option<f64>,
    /// Seconds left; `None` when unknown.
    pub eta: Option<u64>,
}

#[derive(Debug, Default)]
struct Stream {
    downloaded: u64,
    total: u64,
    estimated: bool,
}

#[derive(Clone, Copy, Debug)]
struct Sample {
    at: Instant,
    /// Bytes of the whole job so far.
    bytes: u64,
    /// Gaps between streams so far: time that was no fault of the link.
    gaps: Duration,
}

#[derive(Debug, Default)]
struct Inner {
    /// Sum of the chosen streams' sizes, when known: the total while the
    /// second stream of a merge has not started yet.
    expected: u64,
    /// The key a stream goes by -> bytes (a merge downloads video, then audio).
    streams: BTreeMap<String, Stream>,
    /// The format yt-dlp announced (`before_dl`) for the stream to come.
    format: Option<String>,
    /// A format was announced and no exact count followed yet.
    new_stream: bool,
    /// The key of the stream aria2c's interface last told about.
    exact_key: Option<String>,
    samples: VecDeque<Sample>,
    /// The downloader's own speed, and when it said so.
    reported: Option<(Instant, f64)>,
    /// Since when a stream ended and the next has not begun.
    gap: Option<Instant>,
    gaps: Duration,
    /// Where the stream stalled at the last retry.
    stalled_at: Option<u64>,
    /// Exact counts arrived: rounded ones say nothing more.
    exact: bool,
    /// When the job's bytes last grew.
    moved_at: Option<Instant>,
}

/// The shared state of a run: yt-dlp's lines and aria2c's interface both
/// report into it, and the job is told what it reads.
#[derive(Debug, Default)]
pub struct Meter {
    inner: Mutex<Inner>,
}

fn lock(inner: &Mutex<Inner>) -> MutexGuard<'_, Inner> {
    inner
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn bytes(inner: &Inner) -> u64 {
    inner.streams.values().map(|stream| stream.downloaded).sum()
}

fn stalled(inner: &Inner) -> bool {
    inner
        .stalled_at
        .is_some_and(|at| bytes(inner).saturating_sub(at) < RESUMED_BYTES)
}

fn gap_begins(inner: &mut Inner, now: Instant) {
    if !inner.samples.is_empty() {
        inner.gap.get_or_insert(now);
    }
}

/// The entry a line of yt-dlp's belongs to. yt-dlp announces a merge once,
/// by both ids (`299+140`), and its last word on each stream names that
/// stream alone (`299`, then `140`), while the stream's entry may go by the
/// announcement or by aria2c's id: an entry of the same size is that stream,
/// not another one. What matches nothing is a stream of its own.
fn line_key(inner: &Inner, format: &str, total: Option<u64>) -> String {
    if inner.streams.contains_key(format) {
        return format.to_string();
    }
    total
        .filter(|total| *total > 0)
        .and_then(|total| {
            inner
                .streams
                .iter()
                .find(|(_, stream)| stream.total == total)
                .map(|(key, _)| key.clone())
        })
        .unwrap_or_else(|| format.to_string())
}

impl Meter {
    pub fn new(expected: u64) -> Self {
        Self {
            inner: Mutex::new(Inner {
                expected,
                ..Default::default()
            }),
        }
    }

    /// A stream is about to begin (yt-dlp's `before_dl`): a stream that was
    /// down is back, and if another ended before this one, the time in
    /// between was no fault of the link.
    pub fn started(&self, format: &str) {
        self.started_at(Instant::now(), format);
    }

    pub fn started_at(&self, now: Instant, format: &str) {
        let mut inner = lock(&self.inner);
        inner.stalled_at = None;
        inner.format = Some(format.to_string());
        inner.new_stream = true;
        gap_begins(&mut inner, now);
    }

    /// aria2c's download ended: the next stream may take a moment to begin.
    pub fn stream_ended(&self) {
        gap_begins(&mut lock(&self.inner), Instant::now());
    }

    pub fn stream_ended_at(&self, now: Instant) {
        gap_begins(&mut lock(&self.inner), now);
    }

    pub fn sample(&self, report: Report<'_>) {
        self.sample_at(Instant::now(), report);
    }

    pub fn sample_at(&self, now: Instant, report: Report<'_>) {
        let mut inner = lock(&self.inner);
        if inner.exact && matches!(report, Report::Summary { .. }) {
            return;
        }
        let before = bytes(&inner);
        let (key, downloaded, total, estimated) = match report {
            Report::Line {
                format,
                downloaded,
                total,
                estimated,
            } => {
                inner.exact = true;
                inner.new_stream = false;
                let key = line_key(&inner, format, total);
                inner.exact_key = Some(key.clone());
                (key, downloaded, total, estimated)
            }
            Report::Summary {
                gid,
                downloaded,
                total,
            } => (gid.to_string(), downloaded, total, false),
            Report::Rpc {
                gid,
                downloaded,
                total,
            } => {
                // The same file, fetched again by another aria2c (a retry
                // inside yt-dlp's run), is the same stream: it has the same
                // size. A new file is a new stream, announced or not.
                let again = !inner.new_stream
                    && inner
                        .exact_key
                        .as_deref()
                        .and_then(|key| inner.streams.get(key))
                        .is_some_and(|stream| stream.total == 0 || stream.total == total);
                // The summary lines may have come first: they name the
                // download by the start of its id (`[#f6a3a7 …]`). That entry
                // is this stream, not another one, or it counts twice.
                let by_summary = inner
                    .streams
                    .keys()
                    .find(|key| key.len() < gid.len() && gid.starts_with(key.as_str()))
                    .cloned();
                let key = if again {
                    inner.exact_key.clone().unwrap_or_default()
                } else if let Some(key) = by_summary {
                    key
                } else if inner.new_stream {
                    inner.format.clone().unwrap_or_else(|| gid.to_string())
                } else {
                    gid.to_string()
                };
                inner.exact = true;
                inner.new_stream = false;
                inner.exact_key = Some(key.clone());
                (key, downloaded, Some(total), false)
            }
        };
        let stream = inner.streams.entry(key).or_default();
        stream.downloaded = downloaded;
        if let Some(total) = total.filter(|total| *total > 0) {
            stream.total = total;
            stream.estimated = estimated;
        }
        if bytes(&inner) > before {
            inner.moved_at = Some(now);
        }
        // The gap ends with the first bytes of the next stream.
        if let Some(since) = inner.gap.take() {
            let gap = now.saturating_duration_since(since);
            if gap <= GAP_MAX {
                inner.gaps += gap;
            }
        }
        let sample = Sample {
            at: now,
            bytes: bytes(&inner),
            gaps: inner.gaps,
        };
        inner.samples.push_back(sample);
        while inner
            .samples
            .front()
            .is_some_and(|sample| now.saturating_duration_since(sample.at) > KEPT)
        {
            inner.samples.pop_front();
        }
    }

    /// The downloader's own speed: shown until the samples span a window.
    pub fn reported(&self, speed: Option<f64>) {
        if let Some(speed) = speed.filter(|speed| speed.is_finite() && *speed >= 0.0) {
            lock(&self.inner).reported = Some((Instant::now(), speed));
        }
    }

    /// yt-dlp lost the stream and reconnects: no speed until real bytes move.
    pub fn retry(&self) {
        let mut inner = lock(&self.inner);
        inner.stalled_at = Some(bytes(&inner));
    }

    /// The stream is down since the last retry, and fewer than
    /// [`RESUMED_BYTES`] have arrived since.
    pub fn is_stalled(&self) -> bool {
        stalled(&lock(&self.inner))
    }

    /// When the job's bytes last grew: `None` before the first byte. A
    /// downloader that keeps saying the same count does not move it.
    pub fn last_moved(&self) -> Option<Instant> {
        lock(&self.inner).moved_at
    }

    pub fn reading(&self) -> Reading {
        self.reading_at(Instant::now())
    }

    pub fn reading_at(&self, now: Instant) -> Reading {
        let inner = lock(&self.inner);
        let downloaded = bytes(&inner);
        let known: u64 = inner.streams.values().map(|stream| stream.total).sum();
        // Down since the last retry: no speed, not even the downloader's word.
        let speed = if stalled(&inner) {
            None
        } else {
            window_speed(&inner, now).or_else(|| {
                inner
                    .reported
                    .filter(|(at, _)| now.saturating_duration_since(*at) <= REPORTED_FRESH)
                    .map(|(_, speed)| speed)
            })
        };
        let total = known.max(inner.expected);
        let eta = match (total, speed) {
            (total, Some(speed)) if total > downloaded && speed > 1.0 => {
                Some(((total - downloaded) as f64 / speed).ceil() as u64)
            }
            _ => None,
        };
        Reading {
            downloaded,
            total,
            estimated: inner.streams.values().any(|stream| stream.estimated),
            speed,
            eta,
        }
    }

    /// What the job shows now.
    pub fn publish(&self, progress: &ProgressHandle) {
        let reading = self.reading();
        progress.set_estimated(reading.estimated);
        progress.set_length(reading.total);
        progress.set_position(reading.downloaded);
        progress.set_rate(reading.speed, reading.eta);
    }
}

/// Bytes a second over the window that ends at the last sample (while a
/// stream is changing, or when one just arrived) or at now (nothing arrived
/// for a while, and that time counts). `None` until the samples span
/// [`MIN_SPAN`].
fn window_speed(inner: &Inner, now: Instant) -> Option<f64> {
    let last = *inner.samples.back()?;
    let gap_running = inner
        .gap
        .is_some_and(|since| now.saturating_duration_since(since) <= GAP_MAX);
    let (at, bytes, gaps) = if gap_running || now.saturating_duration_since(last.at) <= STALE {
        (last.at, last.bytes, last.gaps)
    } else {
        (now, last.bytes, last.gaps)
    };
    let old = inner
        .samples
        .iter()
        .rev()
        .find(|sample| at.saturating_duration_since(sample.at) >= WINDOW)
        .or(inner.samples.front())?;
    let span = at
        .saturating_duration_since(old.at)
        .saturating_sub(gaps.saturating_sub(old.gaps));
    if span < MIN_SPAN {
        return None;
    }
    Some(bytes.saturating_sub(old.bytes) as f64 / span.as_secs_f64())
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIB: u64 = 1024 * 1024;
    const SEC: Duration = Duration::from_secs(1);

    fn at(start: Instant, seconds: u32) -> Instant {
        start + SEC * seconds
    }

    fn rpc(gid: &'static str, downloaded: u64, total: u64) -> Report<'static> {
        Report::Rpc {
            gid,
            downloaded,
            total,
        }
    }

    #[test]
    fn the_speed_is_the_bytes_of_the_last_twenty_seconds() {
        let start = Instant::now();
        let meter = Meter::new(1000 * MIB);
        meter.sample_at(start, rpc("c16313", 0, 1000 * MIB));
        // 1 MiB a second for half a minute.
        for second in 1..=30 {
            meter.sample_at(
                at(start, second),
                rpc("c16313", MIB * u64::from(second), 1000 * MIB),
            );
        }
        let reading = meter.reading_at(at(start, 30));
        assert_eq!(reading.speed, Some(MIB as f64));
        assert_eq!(reading.eta, Some(970));
        assert!(!reading.estimated);
        // Then a minute at an eighth of that: after the window, that is the speed.
        for second in 31..=90 {
            let elapsed = u64::from(second - 30);
            meter.sample_at(
                at(start, second),
                rpc("c16313", 30 * MIB + MIB / 8 * elapsed, 1000 * MIB),
            );
        }
        let reading = meter.reading_at(at(start, 90));
        assert_eq!(reading.speed, Some(MIB as f64 / 8.0));
        assert_eq!(reading.eta, Some(7700));
    }

    #[test]
    fn a_few_samples_go_by_the_downloaders_word() {
        let start = Instant::now();
        let meter = Meter::new(0);
        meter.reported(Some(2306867.0));
        let line = |downloaded| Report::Line {
            format: "137",
            downloaded,
            total: Some(1000),
            estimated: false,
        };
        meter.sample_at(start, line(0));
        meter.sample_at(at(start, 1), line(10));
        let reading = meter.reading_at(at(start, 1));
        assert_eq!(
            reading.speed,
            Some(2306867.0),
            "less than two seconds of samples"
        );
        assert_eq!(
            reading.eta,
            Some(1),
            "by the word, a second is all there is left"
        );
        // Three seconds of samples: the measured speed, not the word.
        meter.sample_at(at(start, 3), line(90));
        let reading = meter.reading_at(at(start, 3));
        assert_eq!(reading.speed, Some(30.0));
        assert_eq!(reading.eta, Some(31));
    }

    #[test]
    fn an_old_word_means_nothing() {
        let start = Instant::now();
        let meter = Meter::new(0);
        meter.sample_at(start, rpc("c16313", 0, 1000));
        meter.reported(Some(5.0));
        let reading = meter.reading_at(at(start, 30));
        assert_eq!(
            reading.speed,
            Some(0.0),
            "one sample, thirty seconds: standing still"
        );
        assert_eq!(reading.eta, None);
    }

    #[test]
    fn a_stalled_stream_has_no_speed_until_bytes_move_again() {
        let start = Instant::now();
        let meter = Meter::new(100 * MIB);
        meter.sample_at(start, rpc("c16313", 0, 100 * MIB));
        for second in 1..=10 {
            meter.sample_at(
                at(start, second),
                rpc("c16313", MIB * u64::from(second), 100 * MIB),
            );
        }
        meter.retry();
        let reading = meter.reading_at(at(start, 10));
        assert!(meter.is_stalled());
        assert_eq!(reading.speed, None);
        assert_eq!(reading.eta, None);
        // A token byte count: still down.
        meter.sample_at(at(start, 11), rpc("c16313", 10 * MIB + 1024, 100 * MIB));
        assert!(meter.is_stalled());
        assert_eq!(meter.reading_at(at(start, 11)).speed, None);
        // More than half a MiB since: back, and the window tells the speed.
        meter.sample_at(at(start, 12), rpc("c16313", 11 * MIB, 100 * MIB));
        assert!(!meter.is_stalled());
        let reading = meter.reading_at(at(start, 12));
        assert_eq!(reading.speed, Some(11.0 * MIB as f64 / 12.0));
        assert_eq!(reading.eta, Some(98));
        // A new stream begins (before_dl): back at once.
        let meter = Meter::new(0);
        meter.retry();
        assert!(meter.is_stalled());
        meter.started_at(at(start, 1), "137");
        assert!(!meter.is_stalled());
    }

    #[test]
    fn nothing_arriving_for_a_while_counts_as_standing_still() {
        let start = Instant::now();
        let meter = Meter::new(100 * MIB);
        meter.sample_at(start, rpc("c16313", 0, 100 * MIB));
        for second in 1..=10 {
            meter.sample_at(
                at(start, second),
                rpc("c16313", MIB * u64::from(second), 100 * MIB),
            );
        }
        // Half a second after the last sample: still the same speed.
        let reading = meter.reading_at(at(start, 10) + Duration::from_millis(500));
        assert_eq!(reading.speed, Some(MIB as f64));
        // Ten seconds later without a byte, half the window is empty.
        let reading = meter.reading_at(at(start, 20));
        assert_eq!(reading.speed, Some(MIB as f64 / 2.0));
        assert_eq!(reading.eta, Some(180));
        // Twenty: all of it.
        let reading = meter.reading_at(at(start, 30));
        assert_eq!(reading.speed, Some(0.0));
        assert_eq!(reading.eta, None);
    }

    #[test]
    fn two_streams_add_up_and_the_expected_size_covers_the_one_not_started() {
        let start = Instant::now();
        let meter = Meter::new(150);
        meter.sample_at(
            start,
            Report::Line {
                format: "137",
                downloaded: 50,
                total: Some(100),
                estimated: true,
            },
        );
        let reading = meter.reading_at(start);
        assert_eq!(
            reading.total, 150,
            "expected covers the audio not yet started"
        );
        assert!(reading.estimated);
        meter.sample_at(
            start,
            Report::Line {
                format: "137",
                downloaded: 50,
                total: Some(100),
                estimated: false,
            },
        );
        meter.sample_at(
            start,
            Report::Line {
                format: "140",
                downloaded: 10,
                total: Some(60),
                estimated: false,
            },
        );
        let reading = meter.reading_at(start);
        assert!(!reading.estimated);
        assert_eq!(reading.downloaded, 60);
        assert_eq!(
            reading.total, 160,
            "the streams' sizes together are more than expected"
        );
    }

    #[test]
    fn rounded_counts_do_not_undo_exact_ones() {
        let start = Instant::now();
        let meter = Meter::new(0);
        meter.sample_at(start, rpc("c16313", 5_000_000, 100 * MIB));
        meter.sample_at(
            start,
            Report::Summary {
                gid: "c16313",
                downloaded: 4_900_000,
                total: Some(100 * MIB),
            },
        );
        assert_eq!(meter.reading_at(start).downloaded, 5_000_000);
        // Before any exact count, a rounded one is all there is.
        let meter = Meter::new(0);
        meter.sample_at(
            start,
            Report::Summary {
                gid: "c16313",
                downloaded: 4_900_000,
                total: Some(100 * MIB),
            },
        );
        assert_eq!(meter.reading_at(start).downloaded, 4_900_000);
    }

    #[test]
    fn the_same_file_fetched_again_is_the_same_stream() {
        let start = Instant::now();
        let meter = Meter::new(0);
        meter.sample_at(start, rpc("c16313", 5_000_000, 100 * MIB));
        // yt-dlp's retry runs another aria2c, for the same file: it goes on
        // from what is on disk, and the two counts are not added.
        meter.sample_at(at(start, 5), rpc("a50f4b", 5_500_000, 100 * MIB));
        let reading = meter.reading_at(at(start, 5));
        assert_eq!(reading.downloaded, 5_500_000);
        assert_eq!(reading.total, 100 * MIB);
        // The audio, announced by yt-dlp: another stream, named by its format.
        meter.started_at(at(start, 7), "140");
        meter.sample_at(at(start, 7), rpc("1b8a3f", 10, 3 * MIB));
        let reading = meter.reading_at(at(start, 7));
        assert_eq!(reading.downloaded, 5_500_010);
        assert_eq!(reading.total, 103 * MIB);
        // Retried too: still the audio.
        meter.sample_at(at(start, 8), rpc("54229b", 20, 3 * MIB));
        assert_eq!(meter.reading_at(at(start, 8)).downloaded, 5_500_020);
        // Another size, with no stream announced, is a new stream anyway.
        meter.sample_at(at(start, 9), rpc("72f0c2", 1_000, 8 * MIB));
        let reading = meter.reading_at(at(start, 9));
        assert_eq!(reading.downloaded, 5_501_020);
        assert_eq!(reading.total, 111 * MIB);
    }

    #[test]
    fn the_time_between_two_streams_is_no_fault_of_the_link() {
        let start = Instant::now();
        let meter = Meter::new(0);
        // The video: 100 MiB, all of it in ten seconds.
        meter.started_at(start, "137");
        meter.sample_at(start, rpc("c16313", 0, 100 * MIB));
        for second in 1..=10 {
            meter.sample_at(
                at(start, second),
                rpc("c16313", 10 * MIB * u64::from(second), 100 * MIB),
            );
        }
        meter.stream_ended_at(at(start, 10));
        // yt-dlp takes four seconds to start the audio: the speed stands.
        let reading = meter.reading_at(at(start, 13));
        assert_eq!(reading.speed, Some(10.0 * MIB as f64));
        // Fifteen seconds of nothing: a stall like any other, the window empties.
        let reading = meter.reading_at(at(start, 26));
        assert_eq!(reading.speed, Some(2.0 * MIB as f64));
        // The audio begins: the four seconds are left out of the window, so
        // the speed is what the link gave before the gap.
        meter.started_at(at(start, 14), "140");
        for second in 14..=20 {
            let elapsed = u64::from(second - 14);
            meter.sample_at(
                at(start, second),
                rpc("a50f4b", 10 * MIB * elapsed, 100 * MIB),
            );
        }
        let reading = meter.reading_at(at(start, 20));
        assert_eq!(reading.speed, Some(10.0 * MIB as f64));
        assert_eq!(reading.downloaded, 160 * MIB);
        assert_eq!(reading.eta, Some(4));
    }

    #[test]
    fn a_long_gap_between_streams_is_a_stall() {
        let start = Instant::now();
        let meter = Meter::new(0);
        meter.started_at(start, "137");
        meter.sample_at(start, rpc("c16313", 0, 100 * MIB));
        for second in 1..=10 {
            meter.sample_at(
                at(start, second),
                rpc("c16313", 10 * MIB * u64::from(second), 100 * MIB),
            );
        }
        meter.stream_ended_at(at(start, 10));
        // Thirty seconds between the streams: they count.
        meter.started_at(at(start, 40), "140");
        let audio = |second: u32| {
            let elapsed = u64::from(second - 40);
            rpc("a50f4b", 10 * MIB * elapsed, 100 * MIB)
        };
        for second in 40..=50 {
            meter.sample_at(at(start, second), audio(second));
        }
        // Measured at second 50, the window reaches back over the gap to the
        // video: forty seconds for a hundred MiB.
        let reading = meter.reading_at(at(start, 50));
        assert_eq!(reading.speed, Some(100.0 * MIB as f64 / 40.0));
        for second in 51..=60 {
            meter.sample_at(at(start, second), audio(second));
        }
        let reading = meter.reading_at(at(start, 60));
        assert_eq!(
            reading.speed,
            Some(10.0 * MIB as f64),
            "the window is all audio"
        );
    }

    #[test]
    fn a_stream_that_went_backwards_is_shown_where_it_is() {
        // An HLS fragment that keeps failing restarts from nothing each try.
        let start = Instant::now();
        let meter = Meter::new(0);
        let line = |downloaded| Report::Line {
            format: "96",
            downloaded,
            total: Some(118_000_000),
            estimated: false,
        };
        meter.sample_at(start, line(11_000_000));
        meter.sample_at(at(start, 3), line(2_000_000));
        let reading = meter.reading_at(at(start, 3));
        assert_eq!(reading.downloaded, 2_000_000);
        assert_eq!(reading.speed, Some(0.0), "never a negative speed");
        assert_eq!(reading.eta, None);
    }

    #[test]
    fn the_last_growth_is_remembered() {
        let start = Instant::now();
        let meter = Meter::new(0);
        assert_eq!(meter.last_moved(), None);
        meter.sample_at(at(start, 0), rpc("a", 0, 1000));
        assert_eq!(meter.last_moved(), None, "nothing has come yet");
        meter.sample_at(at(start, 1), rpc("a", 10, 1000));
        assert_eq!(meter.last_moved(), Some(at(start, 1)));
        // Asked again with the same count: not moved.
        meter.sample_at(at(start, 2), rpc("a", 10, 1000));
        assert_eq!(meter.last_moved(), Some(at(start, 1)));
        meter.sample_at(
            at(start, 3),
            Report::Summary {
                gid: "a",
                downloaded: 10,
                total: Some(1000),
            },
        );
        assert_eq!(meter.last_moved(), Some(at(start, 1)));
        // The second stream of a merge grows the job.
        meter.started_at(at(start, 4), "140");
        meter.sample_at(at(start, 5), rpc("b", 5, 1000));
        assert_eq!(meter.last_moved(), Some(at(start, 5)));
    }

    #[test]
    fn a_summary_and_the_interface_tell_of_one_stream() {
        let start = Instant::now();
        let meter = Meter::new(0);
        meter.started_at(at(start, 0), "137+140");
        // The summary line comes first and names the download by the start
        // of its id, with its size rounded.
        meter.sample_at(
            at(start, 1),
            Report::Summary {
                gid: "f6a3a7",
                downloaded: MIB,
                total: Some(30 * MIB),
            },
        );
        meter.sample_at(
            at(start, 2),
            rpc("f6a3a7c01d2e3f4", 2 * MIB, 30 * MIB + 700_000),
        );
        let reading = meter.reading_at(at(start, 2));
        assert_eq!(
            reading.total,
            30 * MIB + 700_000,
            "counted once, at its exact size"
        );
        assert_eq!(reading.downloaded, 2 * MIB);
        // From now on the interface has the say: a summary changes nothing.
        meter.sample_at(
            at(start, 3),
            Report::Summary {
                gid: "f6a3a7",
                downloaded: 99 * MIB,
                total: Some(99 * MIB),
            },
        );
        assert_eq!(meter.reading_at(at(start, 3)).total, 30 * MIB + 700_000);

        // The other way round: the interface first.
        let meter = Meter::new(0);
        meter.started_at(at(start, 10), "137+140");
        meter.sample_at(at(start, 11), rpc("2089b05ecca3d829", MIB, 50 * MIB));
        meter.sample_at(
            at(start, 12),
            Report::Summary {
                gid: "2089b0",
                downloaded: 2 * MIB,
                total: Some(50 * MIB),
            },
        );
        assert_eq!(meter.reading_at(at(start, 12)).total, 50 * MIB);
        assert_eq!(
            meter.reading_at(at(start, 12)).downloaded,
            MIB,
            "the summary is behind: the exact count stands"
        );
    }

    #[test]
    fn the_last_word_on_each_stream_of_a_merge_is_not_another_stream() {
        let start = Instant::now();
        let (video, audio) = (30 * MIB + 700_000, 3 * MIB + 100_000);
        let line = |format: &'static str, size: u64| Report::Line {
            format,
            downloaded: size,
            total: Some(size),
            estimated: false,
        };
        let meter = Meter::new(0);
        // Said once for both streams; nothing is said when the audio begins.
        meter.started_at(at(start, 0), "299+140");
        meter.sample_at(at(start, 1), rpc("2089b05ecca3d829", MIB, video));
        meter.sample_at(at(start, 2), rpc("2089b05ecca3d829", video, video));
        // yt-dlp's last word on the video names the video alone.
        meter.sample_at(at(start, 2), line("299", video));
        let reading = meter.reading_at(at(start, 2));
        assert_eq!(reading.downloaded, video);
        assert_eq!(reading.total, video, "the video counts once");
        // The audio is known by aria2c's id alone, and then named by yt-dlp.
        meter.sample_at(at(start, 3), rpc("7c1d3e9a5b2f4c6d", 2 * MIB, audio));
        meter.sample_at(at(start, 4), rpc("7c1d3e9a5b2f4c6d", audio, audio));
        meter.sample_at(at(start, 4), line("140", audio));
        let reading = meter.reading_at(at(start, 4));
        assert_eq!(reading.downloaded, video + audio);
        assert_eq!(reading.total, video + audio);

        // A stream that goes by yt-dlp's own lines keeps its name for its key.
        let meter = Meter::new(0);
        meter.sample_at(at(start, 10), line("18", 5 * MIB));
        meter.sample_at(at(start, 11), line("18", 6 * MIB));
        assert_eq!(meter.reading_at(at(start, 11)).total, 6 * MIB);
    }
}
