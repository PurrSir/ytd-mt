# AGENTS.md

Guidance for coding agents working in this repo. `readme.md` describes the product's behaviour. This file covers how to build it and which rules must hold.

## Commands

```bash
cargo fmt --all
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo test --locked --all-targets --all-features
cargo run -- get <url> --kind merged            # CLI one-shot
cargo run --features gui --bin ytd-gui          # GUI
```

Always pass `--all-features` to clippy and tests so the GUI module compiles, the same way CI does.

## Layout

| File | Role |
|---|---|
| `src/tools.rs` | finds, installs and updates yt-dlp, ffmpeg, deno and aria2c (pinned GitHub hosts, SHA-256 checks, size caps; aria2c's release has no checksum file, so its hash is pinned in the plan) |
| `src/ytdlp.rs` | `fetch_info` (`yt-dlp -J`; `Format` and `VideoInfo`, which name a stream's sound track and order the audio choices by the language yt-dlp prefers) and `download` (progress parsing, pause and stop by killing the whole process tree, and a new run after a dropped connection, or after `ytdlp::SILENT` without a byte: aria2c has no timeout for a connection that stays open and silent); when a stream is split, aria2c's summary lines are its progress until its interface answers (`watch_aria2`), its exceptions say why a run failed, and its `.aria2` control file what a run brought) |
| `src/aria2.rs` | aria2c's local interface (JSON-RPC on 127.0.0.1, a free port and a random secret per download): the exact byte count, the pieces of the file, the speed of each connection, and `shutdown`, which ends aria2c once its download has ended |
| `src/meter.rs` | the job's speed and time left: every byte count that arrives is a `Report`, and the speed is the bytes of the last 20 s with the gap between two streams left out |
| `src/langs.rs` | names of language codes for the sound track of a stream (`en` → `English`, `pt-BR` → `Brazilian Portuguese`, `en.desc` → `English (descriptive)`); the tables in `src/langs/data.rs` are generated from CLDR (babel) and ISO 639-3 and sorted by code |
| `src/cookies.rs` | YouTube sign-in: `CookieSource` (a browser or a cookies.txt file), installed-browser detection per OS, the profile folder yt-dlp is pointed to when it would not find one (Chromium from the snap), and plain-words explanations of yt-dlp's cookie errors |
| `src/request.rs` | `DownloadRequest` (the streams chosen, the language of the sound among them) and the yt-dlp arguments it maps to, aria2c's among them when `ToolPaths::split` says a stream is split |
| `src/session.rs` | the GUI queue: synchronous API, an engine thread with its own Tokio runtime, and `Slots` for the parallel limit |
| `src/progress.rs` | `JobSnapshot` (counts, status, and what aria2c tells of the connections and the pieces), `ProgressHandle`, the pause and stop errors, and formatters |
| `src/jobs.rs`, `src/config.rs` | `jobs.json` and `config.json`, written with `fsutil::atomic_write` |
| `src/update.rs` | app self-update for the auto-update toggle |
| `src/gui/` | egui front. Reads snapshots only and never blocks on I/O. `mod.rs` holds `GuiApp`, its frame loop, the header, footer, toasts and restart; `worker.rs` the worker thread; `theme.rs` palettes and glass surfaces; `draft.rs` the link box, folder row and preview card; `queue.rs` the job list and search; `settings.rs` the settings page; `widgets.rs` shared painted widgets |
| `src/main.rs` | clap CLI |
| `.github/workflows/` | `ci.yml` (fmt, clippy, tests on 3 OSes) and `release.yml` (tag `v*.*.*` builds the assets and `SHA256SUMS`) |

## Rules that must hold

- Never block the GUI thread. Network and process work goes to the worker thread or `Session`.
- Fronts only read `JobSnapshot`s. Pause and stop are flags that surface as the `DownloadPaused` and `DownloadStopped` errors, never as failures.
- Killing yt-dlp kills its whole process tree (`ytdlp::kill_tree`). The release builds are PyInstaller launchers with a child process.
- Tool and app downloads only come from `https://github.com/<repo>/releases/download/`, with a SHA-256 check and a size cap. Never widen this to other hosts.
- reqwest uses rustls only, a 20 s connect and 60 s read timeout, and refuses https-to-http redirects. Its one plain-http client is aria2c's interface (`aria2::client`): 127.0.0.1 only, no proxy, no redirects.
- With its interface on, aria2c does not exit when its download ends, and yt-dlp waits for aria2c: `watch_aria2` ends it with `aria2::shutdown` once `aria2::ended` says the download is complete or failed. Never pass `--enable-rpc` without that.
- `config.json` and `jobs.json` keep unknown keys on rewrite. A file that does not parse is moved aside, never fatal.
- Use `anyhow` at boundaries. No `unwrap` on I/O outside tests.
- Release asset names must match `update::asset_name` and the table in `readme.md`.
- Tests live in the same file. Network tests use the in-process HTTP server in `tools.rs` and never hit real GitHub or YouTube.

## Commits

Short, imperative, about why ("fix resume after pause", "kill yt-dlp's child on stop"). When behaviour changes, update `readme.md` and `CHANGELOG.md` in the same change.
