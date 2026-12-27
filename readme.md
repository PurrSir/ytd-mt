# ytd-mt &nbsp;  &nbsp; <a href="#windows"><img src="docs/os-windows.svg" alt="Windows" width="28" height="28" align="absmiddle"></a> <a href="#macos"><img src="docs/os-macos.svg" alt="macOS" width="28" height="28" align="absmiddle"></a> <a href="#linux"><img src="docs/os-linux.svg" alt="Linux" width="28" height="28" align="absmiddle"></a>

**English** | [Русский](readme.ru.md) | [中文（简体）](readme.zh-CN.md) | [हिन्दी](readme.hi.md) | [Español](readme.es.md) | [العربية](readme.ar.md) | [Bahasa Indonesia](readme.id.md)

**Desktop video downloader with a GUI you can set up and a CLI**, built on [yt-dlp](https://github.com/yt-dlp/yt-dlp) and [ffmpeg](https://ffmpeg.org). Paste a link, see a preview, pick what you want, and follow the download queue.

![ytd-gui-mt in the amber theme: the queue with a film's video fetched over four connections, each with its speed, above its finished sound track](docs/queue-mt.png)

> [!NOTE]
> **This is a fork of [danted4/ytd](https://github.com/danted4/ytd), named ytd-mt after its programs (`ytd-mt` and `ytd-gui-mt`).** The original program is there. This page first tells what the fork adds and how to get it, then keeps the original readme, with the fork's additions written into it.

## What this fork adds

### Each stream over several connections

In this build (named `-mt`) every https stream is fetched by [aria2c](https://github.com/abcfy2/aria2-static-build) over as many connections as settings → downloads → **connections per download** allows (1 to 16, 4 unless changed; 1 is yt-dlp's own downloader; on the CLI `--connections N`). Each request is about 4 MiB, so that a connection which drops or slows down holds up only its own piece while the others go on, and a later run continues from the pieces already there. aria2c is installed beside the other tools on first use. Measured on a link that cut every connection after 6 MiB: four connections finished a 64 MiB file in 9 s, where yt-dlp's own downloader needed 147 s. On a clean link it is no faster. A trim is not split, and nothing on macOS is (there is no aria2c build for it).

The queue's row says what the connections do:

- a map of the file's pieces, lit where they are in;
- how many connections are at work out of those allowed (`4 connections`, or `1 of 4 connections` when the server gave fewer);
- the speed of each connection;
- how many had to be opened again after a break (`no reconnects` when none).

The speed and the time left are measured over the last twenty seconds of the whole job, both streams of a merge counted. A connection that stays open and brings nothing is noticed: after 30 s without a byte the download is started again from the pieces already there.

![The settings page's downloads tab in the amber theme: downloads at once, connections per download with 4 chosen, and the cover switch](docs/settings-mt.png)

### A download that survives a bad link

- yt-dlp reconnects a dropped stream up to 20 times, sleeping 1 to 10 s between tries (`reconnecting (3/20): connection reset`). When it gives up anyway, ytd runs it again from the partial files (**retrying**, with the reason and when the next try comes). Only seven tries in a row without a byte fail the job.
- A video's page is read again after a drop (2, 4 and 8 s) instead of failing at once.
- A video that comes in fragments is never saved with one missing.
- **pause** and **stop** work while it waits, and the CLI does the same.

### The language of the sound

A video can offer its sound in several languages, and nothing told which was which. Now every stream with sound ends with its language (`130 kbps · m4a · mp4a · German · 8.96 MB`) in the choices, in the prompts and in `ytd formats`; the card says what the sound comes in (`audio: American English (original) · French · German · …`); where a video is dubbed, its own track comes first; the queue's row says it too (`MP3 · English`). The track picked is asked for by its language when the download starts, because yt-dlp numbers the tracks of such a video anew each time it reads the page.

```text
$ ytd-mt formats https://www.youtube.com/watch?v=0e3GPea1Tyg
$456,000 Squid Game In Real Life!
audio: American English (original) · Russian · Indonesian · Portuguese · Marathi · Polish · Hindi · Italian · Arabic · Thai · Vietnamese · …
id           type   details
249-drc      audio  49 kbps · webm · opus · American English (original) · stable volume · 9.07 MB
249-0        audio  50 kbps · webm · opus · French · 9.16 MB
249-1        audio  50 kbps · webm · opus · German · 9.17 MB
249-2        audio  50 kbps · webm · opus · Japanese · 9.19 MB
249-3        audio  50 kbps · webm · opus · Simplified Chinese · 9.23 MB
…
```

![The card's audio choice, open: six streams of the film, each ending with its language](docs/audio-mt.png)

### Smaller things

- File names keep the letters of every language.
- Chromium installed as a snap (Ubuntu's) works as a YouTube sign-in.
- The readme says how to run the GUI on an older Linux distribution.

## A GUI you can set up

Everything of this is on the settings page (the cog at the top right) or on the preview card:

- **appearance:** one of five colour themes (red, green, amber, blue, violet), and on macOS how strongly the theme colour sits on the frosted window.
- **downloads:** how many downloads run at once (1 to 4), **connections per download** (1, 2, 4, 8 or 16), and whether files get their cover, tags and chapters.
- **each download:** the folder; MP4, MP3, video only or a single file; the quality and the language of each stream; the file name; and a trim.
- **YouTube sign-in:** which browser's account to use when YouTube asks you to confirm you are not a bot, or a cookies.txt file.
- **updates:** the tools' versions and **update tools** (this build does not update itself).

The queue can be searched, and each row paused, resumed, stopped, opened or removed; the list is kept between runs.

![ytd-gui-mt in the amber theme: the preview of Big Buck Bunny with its video and audio choices, each stream ending with its language, and a queue where the film's video is fetched over four connections above two finished rows](docs/gui-mt.png)

Screenshots use Blender Studio's open movies (Creative Commons).

## Getting this fork

**Linux, x86_64.** The [latest release](https://github.com/PurrSir/ytd-mt/releases/latest) has the compiled programs:

| File | What it is |
|---|---|
| `ytd-mt_4.1.12-mt_amd64.deb` | both programs and a menu entry, for Debian and Ubuntu: `sudo apt install ./ytd-mt_4.1.12-mt_amd64.deb` brings in the libraries the GUI needs as well |
| `ytd-mt-4.1.12-mt-linux-x86_64.tar.gz` | the same two programs, the menu entry and `install.sh`, which copies them into `~/.local` for you, for any other distribution |
| `ytd-mt`, `ytd-gui-mt` | the programs one by one |
| `SHA256SUMS` | the checksums of all of these |

**What it runs on.** Linux on x86_64 with glibc 2.35 or newer (the CLI alone manages with 2.34): Ubuntu 22.04 and later, Linux Mint 21 and later, Debian 12 and later, Fedora 36 and later, and the rolling distributions. It does not run on Ubuntu 20.04, Debian 11, RHEL 8 or anything older, on 32-bit and ARM machines, on Alpine, macOS or Windows. It was built and tried on Ubuntu 24.04, and the CLI was also started with the libc of Ubuntu 22.04. On a glibc older than 2.39 the system prints one line at every start about a weak version `GLIBC_2.39` not found; it does no harm. The GUI needs OpenGL and a few X libraries (`libgl1`, `libegl1`, `libx11-6`, `libx11-xcb1`, `libxi6`, `libxcursor1`, `libxrender1`, `libxkbcommon0`, `libxkbcommon-x11-0`, `libwayland-client0`, `libwayland-egl1`), which every desktop has.

The packages hold the two programs only: on first run ytd-mt downloads yt-dlp, ffmpeg, deno and aria2c itself, each checked against its publisher's checksums, as the original does.

**Another system, or an older distribution:** build it from source (Rust 1.85 or newer; on Linux the GUI needs GTK 3, see [Build from source](#build-from-source)):

```bash
git clone --branch multi-thread https://github.com/PurrSir/ytd-mt.git
cd ytd-mt
cargo build --release --locked --bin ytd-mt
cargo build --release --locked --features gui --bin ytd-gui-mt
```

The programs are `target/release/ytd-mt` and `target/release/ytd-gui-mt`. They never update themselves (an update would replace them with the ordinary ytd), and they share the ordinary ytd's settings, cookies and queue, so don't run both at once. Below, read `ytd` as `ytd-mt` and `ytd-gui` as `ytd-gui-mt`.

The fork's branches: `multi-thread` is this build; `fixes` is the original program, under its own names, with what is told under [A download that survives a bad link](#a-download-that-survives-a-bad-link) and [Smaller things](#smaller-things); `main` follows the original.

## The original readme

| Platform&nbsp;/&nbsp;system | How to get it | Notes |
|---|---|---|
| <img src="docs/os-windows.svg" alt="Windows" width="22" height="22" align="absmiddle">&nbsp;**[Windows](#windows)** | [Release](https://github.com/danted4/ytd/releases/latest): `ytd-gui-x86_64-pc-windows-msvc.exe` (GUI), `ytd-x86_64-pc-windows-msvc.exe` (CLI) | Windows 10/11, x64 |
| <img src="docs/os-macos.svg" alt="macOS" width="22" height="22" align="absmiddle">&nbsp;**[macOS](#macos)** | [Release](https://github.com/danted4/ytd/releases/latest): `ytd-gui-<arch>-apple-darwin.app.zip` (GUI), `ytd-<arch>-apple-darwin` (CLI); `aarch64` or `x86_64` | Apple silicon and Intel |
| <img src="docs/os-linux.svg" alt="Linux" width="22" height="22" align="absmiddle">&nbsp;**[Linux](#linux)** | [Release](https://github.com/danted4/ytd/releases/latest): `ytd-gui-x86_64-unknown-linux-gnu` (GUI), `ytd-x86_64-unknown-linux-gnu` (CLI) | x64; GUI needs GTK&nbsp;3 |

**ytd gui**

![ytd gui in the violet theme: the empty link box with its paste button and the download folder at the top, a video preview with format choices, and a queue with one download running and one finished](docs/gui-4.1.12.png)

<table>
   <tr>
   <th>
      queue (phosphor theme)
   </th>
   </tr>
   <tr>
   <td>
      <img src="docs/queue-4.1.0.png" alt="Queue in the green phosphor theme with the search box: one paused download and three finished">
   </td>
   </tr>
   <tr>
   <th>
      settings (violet theme)
   </th>
   </tr>
   <tr>
   <td>
      <img src="docs/settings-4.1.0.png" alt="The settings page in the violet theme: tabs for appearance, downloads, YouTube sign-in and updates, with the colour themes and the macOS window tint">
   </td>
   </tr>
   <tr>
   <th>
      youtube sign-in (when YouTube asks to confirm you're not a bot)
   </th>
   </tr>
   <tr>
   <td>
      <img src="docs/signin-4.1.0.png" alt="The YouTube sign-in card listing the browsers found on the computer and a cookies.txt import">
   </td>
   </tr>
   <tr>
   <th>
      ytd cli
   </th>
   </tr>
   <tr>
   <td>
      <img src="docs/cli-4.1.0.png" alt="ytd get downloading a 30-second mp3 clip from the command line">
   </td>
   </tr>
</table>

Screenshots use Blender Studio's open movies (Creative Commons).

## Prerequisite

- **Nothing to install.** On first run ytd downloads yt-dlp, ffmpeg and deno (the JavaScript runtime yt-dlp uses for YouTube) into its own folder. Each file is checked against its publisher's SHA-256 checksums.
- **ffmpeg is always ytd's own:** ytd installs its own ffmpeg even if one is already installed (on PATH, or from `brew install ffmpeg`), so every computer merges and trims with the same build. On macOS it comes from ytd's static build ([danted4/ffmpeg-macos](https://github.com/danted4/ffmpeg-macos), GPL); on Windows and Linux from the rolling `latest` release of [FFmpeg-Builds/FFmpeg-Builds](https://github.com/FFmpeg-Builds/FFmpeg-Builds) (formerly BtbN/FFmpeg-Builds). An ffmpeg already installed is used only until ytd's own is installed, or while that install fails (for example offline), and ytd says so.

## Windows

1. Open the [latest release](https://github.com/danted4/ytd/releases/latest).
2. Download the GUI and/or the CLI:
   - GUI: `ytd-gui-x86_64-pc-windows-msvc.exe`
   - CLI: `ytd-x86_64-pc-windows-msvc.exe`
3. Double-click the GUI `.exe`, or run the CLI from PowerShell or Command Prompt.

> [!IMPORTANT]
> Windows SmartScreen often shows **Windows protected your PC**, because the builds are not code-signed. The `.exe` did not fail; SmartScreen stopped it.
>
> | ⚠️ | Do this or the app **never starts** |
> |---:|:---|
> | 1️⃣ | Click **More info** |
> | 2️⃣ | Click **Run anyway** |

If Explorer still blocks the file: right-click it → **Properties** → tick **Unblock** → **OK**, and run it again.

## macOS

1. Open the [latest release](https://github.com/danted4/ytd/releases/latest) and download the files for your Mac (Apple silicon `aarch64`, Intel `x86_64`):
   - GUI: `ytd-gui-<arch>-apple-darwin.app.zip`, or the plain binary `ytd-gui-<arch>-apple-darwin`
   - CLI: `ytd-<arch>-apple-darwin`
2. **GUI:** double-click the `.app.zip` to unzip **`ytd.app`** and drag it to **Applications**. The builds are not signed, so clear the quarantine flag GitHub downloads get:

   ```bash
   xattr -dr com.apple.quarantine /Applications/ytd.app
   open /Applications/ytd.app
   ```

   If macOS still blocks it ("Apple cannot check it for malicious software"): right-click **ytd** → **Open** → **Open**, or go to **System Settings → Privacy & Security** → **Open Anyway**.

3. **CLI** (or the plain GUI binary):

   ```bash
   chmod +x ytd-aarch64-apple-darwin
   xattr -d com.apple.quarantine ytd-aarch64-apple-darwin
   ./ytd-aarch64-apple-darwin
   ```

With auto-update on, `ytd.app` updates itself in place from 4.1.2 on (it replaces its binary, stamps the new version and signs the app again). Versions up to 4.1.1 only announce a new version: install 4.1.2 by hand once. Move `ytd.app` to Applications first: an app run from Downloads (or from a folder you can't write to) only announces updates.

## Linux

1. Open the [latest release](https://github.com/danted4/ytd/releases/latest).
2. Download the GUI and/or the CLI:
   - GUI: `ytd-gui-x86_64-unknown-linux-gnu`
   - CLI: `ytd-x86_64-unknown-linux-gnu`
3. Make them executable:

   ```bash
   chmod +x ytd-gui-x86_64-unknown-linux-gnu ytd-x86_64-unknown-linux-gnu
   ```

4. **GUI only:** install GTK 3 and the xcb libraries. On Debian/Ubuntu:

   ```bash
   sudo apt install libgtk-3-0 libxkbcommon0 libxcb-render0 libxcb-shape0 libxcb-xfixes0
   ```

   The CLI does not need these.

5. Run `./ytd-gui-x86_64-unknown-linux-gnu` or `./ytd-x86_64-unknown-linux-gnu`.

### Checksums

`SHA256SUMS` in each release lists the checksum of every file. No Rust is needed to run ytd; building from source is under [Build from source](#build-from-source).

## GUI

1. Paste a video link and press Enter (or click **fetch**). Or click the clipboard at the end of the empty link box: it pastes the first link it finds in what you copied and fetches it at once.
2. Check the preview: thumbnail, title, channel, duration and the link (click it to copy). The link moves from the box into the preview, so the box is empty for the next one.
3. Choose what to download:
   - **MP4**: video and audio merged into an mp4 (recommended)
   - **MP3**: audio only, converted to mp3
   - **VIDEO**: video only, no audio
   - **FILE**: a single stream that already has both (often lower quality)

   Files get the video's cover, title, channel, date, link and chapters, so music and video players show them. The cover goes into MP4 and MP3 only (webm can't hold one), and a trimmed clip gets no chapters. Turn this off under settings → **downloads**.
4. Pick the quality, rename the file if you like, and optionally set trim start/end times.

   Every stream with sound says at the end of its line which language it is in (`130 kbps · m4a · mp4a · German · 8.96 MB`), and under the title the card says what the video's sound comes in (`audio: American English (original) · French · German · …`). Where a video is dubbed, its own track comes first in the audio choice and the dubbed ones follow, and the track picked is asked for by its language when the download starts (yt-dlp numbers such tracks anew each time it reads the page). A job keeps its language for its row in the queue (`MP3 · English`), which the search knows too. When only the video's own language is known, the card says `language: …` instead.
5. Click **add to queue**, or **dismiss** to drop the preview.

Without a name of your own, the file is named after the video's title: every letter and digit is kept, whatever the language (`Как заваривать чай — 60 секунд` becomes `Как-заваривать-чай---60-секунд`), each other character becomes `-`, and the date and time follow. A title too long for a file name is cut at the end of a letter. A name you type keeps its spaces and punctuation; only the characters a file name can't hold on some system (`< > : " / \ | ? *`) become `-`.

Once the box holds text, the clipboard becomes a **×**: it (or Esc) clears the box, and cancels a link that is loading or failed. A preview that already shows stays until you add it, dismiss it, or fetch another link that loads.

The folder under the link box is where downloads go. Click it to choose another one. Downloads already in the queue keep their folder.

Queue:

- An empty queue shows a single line in the middle of the window.
- Downloads run in parallel up to the limit in settings (default 2).
- **This is the multi-thread build (`-mt`).** Each stream is fetched with aria2c over the connections settings → downloads → **connections per download** names (4 unless changed; 1 is yt-dlp's own downloader), each request about 4 MiB, so that a connection which drops or slows holds up only its own piece while the others go on. While a stream is split, its row shows a map of the file (one column per few pieces, lit where they are in; the file starts on the left), how many connections are at work out of those the setting allows (`4 connections`, or `1 of 4 connections` when the server gave fewer), the speed of each when there are several, and how many had to be opened again after a break (`no reconnects` when none). The speed and the time left are measured over the last twenty seconds of the whole job, both streams of a merge counted, and shown as what they are: an estimate (`eta ~1 minute 52 seconds`). A connection that stays open and brings nothing is noticed: after 30 s without a byte the run starts again from the pieces already there, as after a dropped connection. aria2c is installed beside the other tools on first use. A trim is not split. This build never updates itself, and it shares the ordinary ytd's settings, cookies and queue: don't run both at once.
- A new download shows **starting** with a sliding bar while yt-dlp reads the video page, then **downloading** with its progress. A trimmed download has no size until it ends, so its bar keeps sliding. If its audio comes out shorter than its video (YouTube can drop the connection while ffmpeg re-encodes a long trim), ytd renames it `"<name> (short audio)"` and downloads it once more. A second file cut the same way means the video's own audio is shorter: it is kept and the marked one removed. Otherwise the job fails with that reason and keeps the longer file under the marked name, and trying the job again downloads it again. **merging** and **converting** show while ffmpeg finishes the file, then **embedding** while the cover and tags go in. If the cover can't be added, the file is saved without it and its row says **saved without cover**; if the tags can't, it is saved bare (**saved without cover, tags or chapters**).
- **pause** keeps the partial file and **resume** continues from it. **stop** cancels and deletes the partial files.
- **A link that keeps dropping is waited out.** When the connection drops, yt-dlp reconnects on its own: 20 tries, sleeping 1 to 10 s between them, and the row says **reconnecting (3/20): connection reset**. If it gives up anyway, the job shows **retrying** with the reason and when the next try comes (5 s, then 10, 20, 40, 60 and 60), and yt-dlp runs again from the partial files. A try that brought more bytes starts those waits over, so a link that drops every few minutes still gets there. Only when seven tries in a row bring nothing does the job fail, with the reason and how long it tried. **pause** and **stop** work while it waits. A failure of the video itself (private, removed, no such format) is not tried again. Reading a link's page is tried again the same way (after 2, 4 and 8 s) when the connection drops.

A video that comes in fragments (HLS, DASH) is never saved with one missing: when a fragment will not download, the job fails and starts again from that fragment, instead of yt-dlp skipping it and finishing the file without it.
- **search** filters the list by title, link, folder, type, date or status. Esc clears it.
- Click a title to open its folder. The list is saved between runs.

Top bar:

- The title is **ytd**, then the version and **by danted4**: **ytd** goes back to the downloads, the version opens its release on GitHub, and **danted4** opens the author's GitHub profile.
- A tick means the tools are ready.
- **auto-update** (off by default) keeps ytd and its tools current from GitHub Releases. A new version downloads with a progress toast, then a banner offers **restart now** (running downloads are paused and come back paused; on macOS the app restarts in place, keeping its Dock icon) or **later** (it runs from the next start).
- The cog opens the settings page. Settings has four tabs:
  - **appearance**: colour theme, and on macOS the **window tint** (how strongly the theme colour sits on the frosted window; locked at 100% in fullscreen)
  - **downloads**: downloads at once, and **add cover, tags and chapters** (on by default)
  - **YouTube sign-in**: see below
  - **updates**: auto-update, tool versions, **update tools** and **open tools folder**. **update tools** asks GitHub when you press it and downloads only the tools that are missing (a missing ffprobe counts) or behind their latest release; otherwise it says they are up to date. On Windows and Linux, ffmpeg counts as behind once its build is 30 days old, because its publisher releases a new one every day. To repair a tool that is damaged, delete it in **open tools folder** and press **update tools**, or run `ytd tools update --force`.
- A thin bar along the bottom links to **GitHub** (the issues page, to report a problem) and ytd's **Discord** server (an invite anyone can join, to talk about it). Toasts sit above it.

On macOS the window is frosted glass, as in torrenter. Windows and Linux stay opaque.

### "Sign in to confirm you're not a bot"

YouTube sometimes asks a computer to prove it is not a bot, especially after a lot of downloading. ytd then shows **YouTube wants a signed-in browser**, listing the browsers installed on your computer:

- Pick the browser you use YouTube in. ytd reads that browser's YouTube cookies from its profile on disk (no browser window opens) and sends them only to YouTube: links to other sites never get them.
- Each choice is tested before it is saved. If it fails, ytd says why and what to do next (for example: close the browser, or that the browser encrypts its cookies).
- **import cookies.txt…** works with any browser: export youtube.com cookies in Netscape (cookies.txt) format with a cookies.txt browser extension and pick the file.
- Change it, or stop using it, in settings → **YouTube sign-in**.

Supported browsers: Firefox, Chrome, Edge, Brave, Opera, Vivaldi, Chromium, Safari and Whale. What each OS asks for:

- **macOS:** Chrome, Edge, Brave and the other Chromium browsers keep the key to their cookies in the keychain, so macOS asks for your login password the first time ytd reads them. Choose **Always Allow**. With **Allow** it asks again for every video, because every fetch and download reads the cookies again. Safari's cookies need Full Disk Access for ytd (System Settings → Privacy & Security). Firefox asks for nothing.
- **Windows:** Chrome and the other Chromium browsers lock their cookie file while they run (some keep running in the system tray after their window closes), and recent versions encrypt their cookies so that only the browser itself can read them. Closing the browser fixes the lock but not the encryption. Firefox or a cookies.txt file works.
- **Linux:** Chromium browsers keep the key in the desktop keyring (GNOME Keyring or KWallet), which may ask to be unlocked. Chromium installed as a snap (Ubuntu's) keeps its profiles under `~/snap`, and ytd tells yt-dlp where they are.

A cookies.txt export stops working once the browser that exported it refreshes the session's cookies, which YouTube does often. For one that lasts, export from a session nothing else uses: open a private window, sign in to YouTube, go to `youtube.com/robots.txt`, export the cookies, then close the private window without signing out.

## CLI

```text
ytd                      interactive prompts (URL, type, quality, name, trim)
ytd get <url> [options]  download without prompts
ytd formats <url>        list the formats a video offers, each with its language
ytd tools [status|install|update [--force]]
ytd cookies [status|browser <name>|file <path>|off]
```

`ytd tools update` downloads only the tools that are behind their latest release; `--force` re-installs all of them.

Each command first installs any tool ytd is missing, ytd's own ffmpeg included. While that install can't run (offline, or GitHub blocked), every command tries it again and waits for the connection to time out before it carries on with an ffmpeg already installed, with a warning.

`ytd cookies browser firefox` (or `file cookies.txt`) tests the browser's YouTube sign-in and, if it works, uses it from then on. For a single run, add `--cookies-from <browser>` or `--cookies <file>` to any command.

`ytd get` options:

| Option | Meaning |
|---|---|
| `--kind merged\|audio\|video\|single` | what to download (default `merged`) |
| `--video <id\|1080p\|best>` | video stream (default: best) |
| `--audio <id\|best>` | audio stream (default: best: where a video is dubbed, its own track) |
| `--name <file>` | output name, extension optional; without it the file is named after the video's title, as in the GUI |
| `--start <t>` `--end <t>` | trim, e.g. `3`, `3:00` or `1:02:03` |
| `--dir <folder>` | where to save |
| `--connections <N>` | connections per stream for this run (1: yt-dlp's own downloader; default: the setting) |
| `--no-embed` | no cover, tags or chapters for this run (the GUI's **add cover, tags and chapters** setting is the default; works with every command) |

Example: `ytd get https://www.youtube.com/watch?v=jNQXAC9IVRw --kind audio --start 3 --end 0:10`

Ctrl-C cancels a download and removes its partial files.

On a link that keeps dropping, a download is run again from its partial files, as in the GUI (see **A link that keeps dropping is waited out** above), and a video's page is read again after 2, 4 and 8 s.

## Where things go

- **Downloads:** `Downloads/ytd`, or `Downloads/ytd-downloads` when a file named `ytd` (such as the CLI) is already there. Change it with the folder under the link box, or `--dir` in the CLI.
- **Unfinished downloads:** each one keeps its partial files in its own folder under `.ytd-parts` inside the download folder. Stop or remove deletes that folder only; finished files are never touched.
- **Settings, job list and tools:**
  - Windows: `%APPDATA%\ytd`
  - macOS: `~/Library/Application Support/ytd`
  - Linux: `~/.config/ytd`

## Build from source

Needs Rust 1.85 or newer.

```bash
cargo run                                  # CLI (ytd-mt on this branch)
cargo run --features gui --bin ytd-gui-mt  # GUI
cargo test --all-features
```

On Linux the GUI needs `libgtk-3-dev libxkbcommon-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev`.

The Linux release files are built on a current Ubuntu and need a recent glibc: the GUI needs 2.43 or newer, so on an older distribution such as Ubuntu 24.04 (glibc 2.39) it does not start (`version 'GLIBC_2.43' not found`). Build it from source there; it then links to the computer's own glibc.

## Responsible use

ytd is a general-purpose tool built on yt-dlp. Download only what you have the right to download: your own uploads, videos under a licence that allows it (such as Creative Commons), or content the rights holder lets you save.

- Saving a video for personal offline viewing can still go against a site's terms. YouTube's terms, for example, only allow downloads where YouTube offers a download button or link. Copyright law also differs from country to country, so check what applies where you live.
- Don't use ytd to redistribute, re-upload or sell other people's content, or to get around paywalls. It does not decrypt DRM-protected media.
- YouTube sign-in sends your own browser's YouTube cookies, so downloads are made as your account and YouTube's terms apply to that account.

ytd is not affiliated with YouTube, Google, yt-dlp, FFmpeg or Deno. It is provided as is, without warranty, and its authors are not liable for how it is used; see the [license](LICENSE).

## License

[ISC](LICENSE)

## Star History

[![Star History Chart](https://api.star-history.com/svg?repos=danted4/ytd&type=Date)](https://star-history.com/#danted4/ytd&Date)
