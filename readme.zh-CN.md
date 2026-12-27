# ytd-mt &nbsp;  &nbsp; <a href="#windows"><img src="docs/os-windows.svg" alt="Windows" width="28" height="28" align="absmiddle"></a> <a href="#macos"><img src="docs/os-macos.svg" alt="macOS" width="28" height="28" align="absmiddle"></a> <a href="#linux"><img src="docs/os-linux.svg" alt="Linux" width="28" height="28" align="absmiddle"></a>

**English** | [Русский](readme.ru.md) | [中文（简体）](readme.zh-CN.md) | [हिन्दी](readme.hi.md) | [Español](readme.es.md) | [العربية](readme.ar.md) | [Bahasa Indonesia](readme.id.md)

**带可自定义图形界面和命令行版的桌面视频下载器**，基于 [yt-dlp](https://github.com/yt-dlp/yt-dlp) 和 [ffmpeg](https://ffmpeg.org) 构建。粘贴链接，查看预览，挑选想要的内容，然后随时关注下载队列。

![琥珀色主题下的 ytd-gui-mt：队列中一部影片的视频正通过四条连接下载，每条连接都显示着速度，排在它已完成的音轨上方](docs/queue-mt.png)

> [!NOTE]
> **这是 [danted4/ytd](https://github.com/danted4/ytd) 的分叉版本，以它的程序（`ytd-mt` 和 `ytd-gui-mt`）命名为 ytd-mt。**原程序在那里。这个页面先介绍分叉版本新增了什么以及如何获取它，然后保留原始 readme，并把分叉版本的补充内容写了进去。

## 这个分叉版本新增的内容

### 每条流通过多条连接下载

在这个构建版本（名为 `-mt`）中，每个 https 流都由 [aria2c](https://github.com/abcfy2/aria2-static-build) 按设置 → downloads → **connections per download** 所允许的连接数来下载（1 到 16，未改动时为 4；1 表示使用 yt-dlp 自带的下载器；在命令行版中是 `--connections N`）。每个请求大约 4 MiB，这样某条连接断开或变慢时只会拖住它自己的那个分块，其他连接照常进行，而之后的运行会从已有的分块接着下载。aria2c 会在首次使用时安装到其他工具旁边。在一条每条连接传到 6 MiB 就会被切断的线路上实测：四条连接用 9 秒下完了一个 64 MiB 的文件，而 yt-dlp 自带的下载器需要 147 秒。在正常的线路上它并不会更快。裁剪不会拆分，在 macOS 上什么都不拆分（没有适用于它的 aria2c 构建）。

队列中的行会显示各条连接在做什么：

- 文件分块的示意图，已下载的分块会点亮；
- 在允许的数量中有多少条连接正在工作（`4 connections`，服务器给出的连接较少时为 `1 of 4 connections`）；
- 每条连接的速度；
- 断开后有多少条连接不得不重新打开（没有时为 `no reconnects`）。

速度和剩余时间按整个任务最近二十秒的情况计算，合并时的两条流都算在内。一直开着却没有传来任何数据的连接会被注意到：30 秒内没有收到一个字节，下载就会从已有的分块重新开始。

![琥珀色主题下设置页面的 downloads 标签页：同时下载数、每个下载的连接数（选的是 4）以及封面开关](docs/settings-mt.png)

### 经得住糟糕线路的下载

- yt-dlp 会对断开的流重新连接，最多 20 次，两次尝试之间休眠 1 到 10 秒（`reconnecting (3/20): connection reset`）。如果它最终还是放弃了，ytd 会从未下载完的文件重新运行（**retrying**，并显示原因和下一次尝试的时间）。只有连续七次尝试都没有收到一个字节，任务才会失败。
- 断线后会重新读取视频页面（分别在 2、4、8 秒后），而不是立即失败。
- 以分段形式传输的视频绝不会缺着一段就保存。
- 等待期间 **pause** 和 **stop** 仍然有效，命令行版也一样。

### 声音的语言

一个视频可以提供多种语言的声音，而以前没有任何说明能区分哪个是哪个。现在，在选择列表、命令行提示和 `ytd formats` 的输出里，每个带声音的流都以它的语言结尾（`130 kbps · m4a · mp4a · German · 8.96 MB`）；卡片会说明声音有哪些语言（`audio: American English (original) · French · German · …`）；视频有配音版本时，它自己的音轨排在最前；队列中的行也会显示（`MP3 · English`）。下载开始时会按语言来请求所选的音轨，因为 yt-dlp 每次读取这类视频的页面时都会重新给它的音轨编号。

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

![卡片中展开的音频选项：影片的六条流，每条都以它的语言结尾](docs/audio-mt.png)

### 一些小改进

- 文件名保留每一种语言的文字。
- 以 snap 形式安装的 Chromium（Ubuntu 自带的那种）可以用作 YouTube 登录方式。
- readme 里说明了如何在较旧的 Linux 发行版上运行图形界面。

## 可自定义的图形界面

以上这些都在设置页面（右上角的齿轮图标）或预览卡片上：

- **appearance**：五种配色主题之一（红、绿、琥珀、蓝、紫），在 macOS 上还有主题色在磨砂窗口上的浓淡程度。
- **downloads**：同时运行的下载数量（1 到 4）、**connections per download**（1、2、4、8 或 16），以及是否为文件添加封面、标签和章节。
- **each download**：文件夹；MP4、MP3、仅视频或单个文件；每条流的质量和语言；文件名；以及裁剪。
- **YouTube sign-in**：当 YouTube 要求你确认自己不是机器人时，使用哪个浏览器的账号，或者使用一个 cookies.txt 文件。
- **updates**：各个工具的版本和 **update tools**（这个构建版本不会自我更新）。

队列可以搜索，每一行都可以暂停、恢复、停止、打开或移除；列表会在多次运行之间保留。

![琥珀色主题下的 ytd-gui-mt：Big Buck Bunny 的预览及其视频和音频选项，每条流都以它的语言结尾；下面的队列中，影片的视频正通过四条连接下载，位于两个已完成的行上方](docs/gui-mt.png)

截图使用的是 Blender Studio 的开源电影（Creative Commons）。

## 获取这个分叉版本

**Linux，x86_64。**[最新发布版本](https://github.com/PurrSir/ytd-mt/releases/latest)里有编译好的程序：

| 文件 | 这是什么 |
|---|---|
| `ytd-mt_4.1.12-mt_amd64.deb` | 两个程序和一个菜单项，适用于 Debian 和 Ubuntu：`sudo apt install ./ytd-mt_4.1.12-mt_amd64.deb` 会连同图形界面所需的库一起安装 |
| `ytd-mt-4.1.12-mt-linux-x86_64.tar.gz` | 同样的两个程序、菜单项和 `install.sh`（它会替你把它们复制到 `~/.local`），适用于其他任何发行版 |
| `ytd-mt`、`ytd-gui-mt` | 逐个提供的程序 |
| `SHA256SUMS` | 以上所有文件的校验和 |

**运行环境。**x86_64 上的 Linux，带 glibc 2.35 或更新版本（仅命令行版在 2.34 上也能运行）：Ubuntu 22.04 及以后、Linux Mint 21 及以后、Debian 12 及以后、Fedora 36 及以后，以及滚动更新的发行版。它不能在 Ubuntu 20.04、Debian 11、RHEL 8 或更旧的版本上运行，也不能在 32 位和 ARM 机器、Alpine、macOS 或 Windows 上运行。它是在 Ubuntu 24.04 上构建和测试的，命令行版还用 Ubuntu 22.04 的 libc 启动过。在早于 2.39 的 glibc 上，系统每次启动都会打印一行信息，说找不到弱版本 `GLIBC_2.39`；这没有什么危害。图形界面需要 OpenGL 和几个 X 库（`libgl1`、`libegl1`、`libx11-6`、`libx11-xcb1`、`libxi6`、`libxcursor1`、`libxrender1`、`libxkbcommon0`、`libxkbcommon-x11-0`、`libwayland-client0`、`libwayland-egl1`），每个桌面环境都有这些库。

软件包里只有这两个程序：首次运行时，ytd-mt 会自己下载 yt-dlp、ffmpeg、deno 和 aria2c，每一个都会对照其发布者的校验和进行核对，与原版的做法一样。

**其他系统，或较旧的发行版：**从源代码构建（Rust 1.85 或更新版本；在 Linux 上图形界面需要 GTK 3，参见[从源代码构建](#从源代码构建)）：

```bash
git clone --branch multi-thread https://github.com/PurrSir/ytd-mt.git
cd ytd-mt
cargo build --release --locked --bin ytd-mt
cargo build --release --locked --features gui --bin ytd-gui-mt
```

生成的程序是 `target/release/ytd-mt` 和 `target/release/ytd-gui-mt`。它们从不自我更新（更新会把它们换成普通的 ytd），而且与普通的 ytd 共用设置、cookies 和队列，所以不要同时运行两者。下文中，请把 `ytd` 理解为 `ytd-mt`，把 `ytd-gui` 理解为 `ytd-gui-mt`。

分叉版本的分支：`multi-thread` 就是这个构建版本；`fixes` 是原程序，沿用它自己的名字，并带有[经得住糟糕线路的下载](#经得住糟糕线路的下载)和[一些小改进](#一些小改进)两节所述的内容；`main` 跟随原版。

## 原始 readme

| 平台&nbsp;/&nbsp;系统 | 如何获取 | 备注 |
|---|---|---|
| <img src="docs/os-windows.svg" alt="Windows" width="22" height="22" align="absmiddle">&nbsp;**[Windows](#windows)** | [发布版本](https://github.com/danted4/ytd/releases/latest)：`ytd-gui-x86_64-pc-windows-msvc.exe`（图形界面版）、`ytd-x86_64-pc-windows-msvc.exe`（命令行版） | Windows 10/11, x64 |
| <img src="docs/os-macos.svg" alt="macOS" width="22" height="22" align="absmiddle">&nbsp;**[macOS](#macos)** | [发布版本](https://github.com/danted4/ytd/releases/latest)：`ytd-gui-<arch>-apple-darwin.app.zip`（图形界面版）、`ytd-<arch>-apple-darwin`（命令行版）；`aarch64` 或 `x86_64` | Apple silicon 和 Intel |
| <img src="docs/os-linux.svg" alt="Linux" width="22" height="22" align="absmiddle">&nbsp;**[Linux](#linux)** | [发布版本](https://github.com/danted4/ytd/releases/latest)：`ytd-gui-x86_64-unknown-linux-gnu`（图形界面版）、`ytd-x86_64-unknown-linux-gnu`（命令行版） | x64；图形界面需要 GTK&nbsp;3 |

**ytd 图形界面**

![紫色主题下的 ytd 图形界面：顶部是带粘贴按钮的空链接输入框和下载文件夹，中间是带格式选项的视频预览，下面是一个下载正在运行、一个已完成的队列](docs/gui-4.1.12.png)

<table>
   <tr>
   <th>
      队列（phosphor 主题）
   </th>
   </tr>
   <tr>
   <td>
      <img src="docs/queue-4.1.0.png" alt="带搜索框的绿色 phosphor 主题下的队列：一个已暂停的下载和三个已完成的下载">
   </td>
   </tr>
   <tr>
   <th>
      设置（紫色主题）
   </th>
   </tr>
   <tr>
   <td>
      <img src="docs/settings-4.1.0.png" alt="紫色主题下的设置页面：外观、下载、YouTube 登录和更新这几个标签页，以及配色主题和 macOS 的窗口色调">
   </td>
   </tr>
   <tr>
   <th>
      YouTube 登录（当 YouTube 要求确认你不是机器人时）
   </th>
   </tr>
   <tr>
   <td>
      <img src="docs/signin-4.1.0.png" alt="YouTube 登录卡片，列出了电脑上找到的浏览器和一个 cookies.txt 导入选项">
   </td>
   </tr>
   <tr>
   <th>
      ytd 命令行
   </th>
   </tr>
   <tr>
   <td>
      <img src="docs/cli-4.1.0.png" alt="在命令行中用 ytd get 下载一段 30 秒的 mp3 片段">
   </td>
   </tr>
</table>

截图使用的是 Blender Studio 的开源电影（Creative Commons）。

## 前置条件

- **无需安装任何东西。**首次运行时，ytd 会把 yt-dlp、ffmpeg 和 deno（yt-dlp 用于 YouTube 的 JavaScript 运行时）下载到它自己的文件夹里。每个文件都会对照其发布者的 SHA-256 校验和进行核对。
- **ffmpeg 始终是 ytd 自己的：**即使系统里已经装了 ffmpeg（在 PATH 中，或是用 `brew install ffmpeg` 装的），ytd 也会安装自己的一份，这样每台电脑上都用同一个构建版本进行合并和裁剪。在 macOS 上，它来自 ytd 的静态构建版本（[danted4/ffmpeg-macos](https://github.com/danted4/ffmpeg-macos)，GPL）；在 Windows 和 Linux 上，它来自 [FFmpeg-Builds/FFmpeg-Builds](https://github.com/FFmpeg-Builds/FFmpeg-Builds) 滚动更新的 `latest` 发布版本（以前名为 BtbN/FFmpeg-Builds）。已经安装的 ffmpeg 只在 ytd 自己的那份安装好之前使用，或者在那次安装失败期间（例如离线时）使用，并且 ytd 会说明这一点。

## Windows

1. 打开[最新发布版本](https://github.com/danted4/ytd/releases/latest)。
2. 下载图形界面版和/或命令行版：
   - 图形界面版：`ytd-gui-x86_64-pc-windows-msvc.exe`
   - 命令行版：`ytd-x86_64-pc-windows-msvc.exe`
3. 双击图形界面版的 `.exe`，或者在 PowerShell 或命令提示符中运行命令行版。

> [!IMPORTANT]
> Windows SmartScreen 经常显示 **Windows protected your PC**，因为这些构建版本没有代码签名。`.exe` 本身没有出问题；是 SmartScreen 拦住了它。
>
> | ⚠️ | 请这样操作，否则应用**永远无法启动** |
> |---:|:---|
> | 1️⃣ | 点击 **More info** |
> | 2️⃣ | 点击 **Run anyway** |

如果资源管理器仍然阻止该文件：右键点击它 → **Properties** → 勾选 **Unblock** → **OK**，然后再运行一次。

## macOS

1. 打开[最新发布版本](https://github.com/danted4/ytd/releases/latest)，为你的 Mac 下载对应的文件（Apple silicon 用 `aarch64`，Intel 用 `x86_64`）：
   - 图形界面版：`ytd-gui-<arch>-apple-darwin.app.zip`，或者单独的二进制文件 `ytd-gui-<arch>-apple-darwin`
   - 命令行版：`ytd-<arch>-apple-darwin`
2. **图形界面版：**双击 `.app.zip` 解压出 **`ytd.app`**，并把它拖到 **Applications**。这些构建版本没有签名，所以要清除 GitHub 下载的文件会带上的隔离标记：

   ```bash
   xattr -dr com.apple.quarantine /Applications/ytd.app
   open /Applications/ytd.app
   ```

   如果 macOS 仍然阻止它（“Apple cannot check it for malicious software”）：右键点击 **ytd** → **Open** → **Open**，或者前往 **System Settings → Privacy & Security** → **Open Anyway**。

3. **命令行版**（或图形界面版的单独二进制文件）：

   ```bash
   chmod +x ytd-aarch64-apple-darwin
   xattr -d com.apple.quarantine ytd-aarch64-apple-darwin
   ./ytd-aarch64-apple-darwin
   ```

开启自动更新后，`ytd.app` 从 4.1.2 版开始会就地自我更新（它会替换自己的二进制文件、写入新版本号并重新给应用签名）。4.1.1 及更早的版本只会提示有新版本：请手动安装一次 4.1.2。要先把 `ytd.app` 移到 Applications：从 Downloads（或从你没有写入权限的文件夹）运行的应用只会提示有更新。

## Linux

1. 打开[最新发布版本](https://github.com/danted4/ytd/releases/latest)。
2. 下载图形界面版和/或命令行版：
   - 图形界面版：`ytd-gui-x86_64-unknown-linux-gnu`
   - 命令行版：`ytd-x86_64-unknown-linux-gnu`
3. 将它们设为可执行：

   ```bash
   chmod +x ytd-gui-x86_64-unknown-linux-gnu ytd-x86_64-unknown-linux-gnu
   ```

4. **仅图形界面版：**安装 GTK 3 和 xcb 库。在 Debian/Ubuntu 上：

   ```bash
   sudo apt install libgtk-3-0 libxkbcommon0 libxcb-render0 libxcb-shape0 libxcb-xfixes0
   ```

   命令行版不需要这些。

5. 运行 `./ytd-gui-x86_64-unknown-linux-gnu` 或 `./ytd-x86_64-unknown-linux-gnu`。

### 校验和

每个发布版本里的 `SHA256SUMS` 列出了每个文件的校验和。运行 ytd 不需要 Rust；从源代码构建的方法见[从源代码构建](#从源代码构建)。

## 图形界面

1. 粘贴视频链接并按 Enter 键（或点击 **fetch**）。也可以点击空链接输入框末尾的剪贴板图标：它会粘贴在你复制的内容中找到的第一个链接，并立即开始获取。
2. 查看预览：缩略图、标题、频道、时长和链接（点击链接即可复制）。链接会从输入框移到预览中，这样输入框就空出来，可以输入下一个。
3. 选择要下载的内容：
   - **MP4**：视频和音频合并成一个 mp4（推荐）
   - **MP3**：仅音频，转换为 mp3
   - **VIDEO**：仅视频，不含音频
   - **FILE**：一条已经同时包含两者的流（通常质量较低）

   文件会带上视频的封面、标题、频道、日期、链接和章节，这样音乐和视频播放器就能显示它们。封面只会写入 MP4 和 MP3（webm 容纳不了封面），裁剪过的片段不带章节。可以在设置 → **downloads** 下关闭这个功能。
4. 选择质量，愿意的话可以重命名文件，还可以按需设置裁剪的起止时间。

   每个带声音的流都在行末标出它的语言（`130 kbps · m4a · mp4a · German · 8.96 MB`），卡片在标题下方说明视频的声音有哪些语言（`audio: American English (original) · French · German · …`）。视频有配音版本时，它自己的音轨在音频选项中排在最前，配音的跟在后面；下载开始时会按语言请求所选的音轨（yt-dlp 每次读取页面时都会重新给这类音轨编号）。任务会为自己的队列行保留语言（`MP3 · English`），搜索也能识别它。如果只知道视频自身的语言，卡片会改为显示 `language: …`。
5. 点击 **add to queue**，或点击 **dismiss** 放弃这个预览。

如果你没有自己指定名称，文件就以视频的标题命名：无论是什么语言，所有字母和数字都会保留（`Как заваривать чай — 60 секунд` 会变成 `Как-заваривать-чай---60-секунд`），其他每个字符都变成 `-`，后面再加上日期和时间。对于文件名来说太长的标题会在某个字母的末尾截断。你输入的名称会保留其中的空格和标点；只有在某些系统上文件名不能包含的字符（`< > : " / \ | ? *`）会变成 `-`。

一旦输入框里有了文字，剪贴板图标就会变成 **×**：点击它（或按 Esc）会清空输入框，并取消正在加载或已失败的链接。已经显示出来的预览会一直保留，直到你添加它、放弃它，或者获取另一个能成功加载的链接。

链接输入框下方的文件夹就是下载保存的位置。点击它可以另选一个。已在队列中的下载会保留各自的文件夹。

队列：

- 空队列会在窗口中央显示一行文字。
- 下载会并行运行，最多达到设置中的上限（默认为 2）。
- **这是多线程构建版本（`-mt`）。**每条流都由 aria2c 下载，连接数由设置 → downloads → **connections per download** 指定（未改动时为 4；1 表示使用 yt-dlp 自带的下载器），每个请求大约 4 MiB，这样某条连接断开或变慢时只会拖住它自己的那个分块，其他连接照常进行。流被拆分时，它的行会显示文件分块的示意图（每几块为一列，已下载的会点亮；文件从左边开始）、在设置允许的数量中有多少条连接正在工作（`4 connections`，服务器给出的连接较少时为 `1 of 4 connections`）、有多条连接时每条的速度，以及断开后有多少条连接不得不重新打开（没有时为 `no reconnects`）。速度和剩余时间按整个任务最近二十秒的情况计算，合并时的两条流都算在内，并且会如实显示为估算值（`eta ~1 minute 52 seconds`）。一直开着却没有传来任何数据的连接会被注意到：30 秒内没有收到一个字节，运行就会从已有的分块重新开始，与连接断开后的处理一样。aria2c 会在首次使用时安装到其他工具旁边。裁剪不会拆分。这个构建版本从不自我更新，并且与普通的 ytd 共用设置、cookies 和队列：不要同时运行两者。
- 新的下载在 yt-dlp 读取视频页面期间显示 **starting**，并带有一条滑动的进度条，随后显示 **downloading** 及其进度。裁剪的下载在结束前没有确定的文件大小，所以它的进度条会一直滑动。如果它的音频比视频短（在 ffmpeg 为一段较长的裁剪重新编码时，YouTube 可能会断开连接），ytd 会把它重命名为 `"<name> (short audio)"` 并再下载一次。如果第二个文件也同样被截短，说明视频本身的音频就是短的：保留第二个文件，删除带标记的那个。否则任务会以这个原因失败，并以带标记的名称保留较长的那个文件，再试一次任务会重新下载它。ffmpeg 完成文件处理期间会显示 **merging** 和 **converting**，随后在写入封面和标签时显示 **embedding**。如果无法添加封面，文件会不带封面保存，它的行会显示 **saved without cover**；如果无法添加标签，文件会不带这些内容保存（**saved without cover, tags or chapters**）。
- **pause** 保留未下载完的文件，**resume** 从它继续。**stop** 取消下载并删除未下载完的文件。
- **总是掉线的线路，就等它过去。**连接断开时，yt-dlp 会自行重连：尝试 20 次，两次之间休眠 1 到 10 秒，该行会显示 **reconnecting (3/20): connection reset**。如果它最终还是放弃了，任务会显示 **retrying**，并给出原因和下一次尝试的时间（5 秒，然后是 10、20、40、60、60 秒），yt-dlp 会从未下载完的文件重新运行。只要有一次尝试带来了更多字节，这些等待就会从头计时，所以每隔几分钟就掉一次线的线路最终也能下完。只有连续七次尝试都没有带来任何字节，任务才会失败，并给出原因以及它尝试了多久。等待期间 **pause** 和 **stop** 仍然有效。视频本身的问题（私有、已删除、没有这种格式）不会再尝试。读取链接页面的操作在连接断开时也会以同样的方式重试（分别在 2、4、8 秒后）。

以分段形式传输的视频（HLS、DASH）绝不会缺着一段就保存：某个分段下载不下来时，任务会失败，并从那个分段重新开始，而不是由 yt-dlp 跳过它、生成一个缺了这一段的文件。
- **search** 会按标题、链接、文件夹、类型、日期或状态筛选列表。按 Esc 可清空它。
- 点击标题可以打开它所在的文件夹。列表会在多次运行之间保留。

顶栏：

- 标题是 **ytd**，后面是版本号和 **by danted4**：点击 **ytd** 回到下载页面，点击版本号会打开它在 GitHub 上的发布页面，点击 **danted4** 会打开作者的 GitHub 主页。
- 打勾表示工具已就绪。
- **auto-update**（默认关闭）让 ytd 及其工具通过 GitHub Releases 保持最新。新版本下载时会显示带进度的浮动提示，随后出现一条横幅，提供 **restart now**（正在运行的下载会暂停，重启后仍处于暂停状态；在 macOS 上应用会就地重启，并保留它在 Dock 中的图标）或 **later**（更新在下次启动时才进行）。
- 齿轮图标打开设置页面。设置有四个标签页：
  - **appearance**：配色主题，在 macOS 上还有 **window tint**（主题色在磨砂窗口上的浓淡程度；全屏时锁定为 100%）
  - **downloads**：同时下载数，以及 **add cover, tags and chapters**（默认开启）
  - **YouTube sign-in**：见下文
  - **updates**：自动更新、各工具的版本、**update tools** 和 **open tools folder**。按下 **update tools** 时它会询问 GitHub，只下载缺失的工具（缺少 ffprobe 也算）或落后于最新发布版本的工具；否则它会告诉你工具都是最新的。在 Windows 和 Linux 上，ffmpeg 的构建版本一旦满 30 天就算落后，因为它的发布者每天都会发布新的。要修复损坏的工具，请在 **open tools folder** 中删除它，然后按下 **update tools**，或者运行 `ytd tools update --force`。
- 底部有一条细栏，链接到 **GitHub**（issues 页面，用来报告问题）和 ytd 的 **Discord** 服务器（任何人都可以通过邀请加入，在那里讨论它）。浮动提示显示在这条细栏的上方。

在 macOS 上，窗口是磨砂玻璃效果，与 torrenter 中的一样。在 Windows 和 Linux 上窗口保持不透明。

### “Sign in to confirm you're not a bot”

YouTube 有时会要求一台电脑证明自己不是机器人，尤其是在大量下载之后。这时 ytd 会显示 **YouTube wants a signed-in browser**，并列出你电脑上安装的浏览器：

- 选择你用来访问 YouTube 的浏览器。ytd 会从该浏览器在磁盘上的配置文件中读取它的 YouTube cookies（不会打开任何浏览器窗口），并且只把它们发送给 YouTube：指向其他站点的链接永远拿不到它们。
- 每个选择在保存之前都会经过测试。如果测试失败，ytd 会说明原因以及接下来该做什么（例如：关闭浏览器，或者提示该浏览器对自己的 cookies 进行了加密）。
- **import cookies.txt…** 适用于任何浏览器：用浏览器的 cookies.txt 扩展把 youtube.com 的 cookies 导出为 Netscape（cookies.txt）格式，然后选择这个文件。
- 可以在设置 → **YouTube sign-in** 中更改或停止使用它。

支持的浏览器：Firefox、Chrome、Edge、Brave、Opera、Vivaldi、Chromium、Safari 和 Whale。各个操作系统的要求如下：

- **macOS：**Chrome、Edge、Brave 和其他 Chromium 系浏览器把 cookies 的密钥保存在钥匙串中，所以 ytd 第一次读取它们时 macOS 会要求输入你的登录密码。请选择 **Always Allow**。如果选 **Allow**，每个视频都会再问一次，因为每次获取和下载都会重新读取 cookies。Safari 的 cookies 需要给 ytd 授予 Full Disk Access 权限（System Settings → Privacy & Security）。Firefox 什么都不要求。
- **Windows：**Chrome 和其他 Chromium 系浏览器在运行期间会锁定它们的 cookie 文件（有些浏览器在窗口关闭后仍留在系统托盘中运行），而且较新的版本会对 cookies 加密，只有浏览器自己才能读取。关闭浏览器可以解除锁定，但解决不了加密。用 Firefox 或 cookies.txt 文件可以。
- **Linux：**Chromium 系浏览器把密钥保存在桌面的密钥环（GNOME Keyring 或 KWallet）中，它可能会要求解锁。以 snap 形式安装的 Chromium（Ubuntu 自带的那种）把它的配置文件放在 `~/snap` 下，ytd 会告诉 yt-dlp 它们在哪里。

cookies.txt 导出文件会在导出它的浏览器刷新会话 cookies 后失效，而 YouTube 经常这样做。想要一份能用得久的，请从一个没有其他东西在用的会话中导出：打开一个隐私窗口，登录 YouTube，访问 `youtube.com/robots.txt`，导出 cookies，然后在不退出登录的情况下关闭这个隐私窗口。

## 命令行

```text
ytd                      交互式提示（URL、类型、质量、名称、裁剪）
ytd get <url> [options]  不经提示直接下载
ytd formats <url>        列出视频提供的各种格式，每种都带有它的语言
ytd tools [status|install|update [--force]]
ytd cookies [status|browser <name>|file <path>|off]
```

`ytd tools update` 只下载落后于其最新发布版本的工具；`--force` 会重新安装全部工具。

每条命令都会先安装 ytd 缺少的工具，包括 ytd 自己的 ffmpeg。在无法进行这种安装时（离线，或 GitHub 被屏蔽），每条命令都会再尝试一次，并等待连接超时，然后才继续使用已经安装的 ffmpeg，同时给出警告。

`ytd cookies browser firefox`（或 `file cookies.txt`）会测试该浏览器的 YouTube 登录，如果可用，从那时起就使用它。若只针对单次运行，可以给任何命令加上 `--cookies-from <browser>` 或 `--cookies <file>`。

`ytd get` 的选项：

| 选项 | 含义 |
|---|---|
| `--kind merged\|audio\|video\|single` | 要下载的内容（默认为 `merged`） |
| `--video <id\|1080p\|best>` | 视频流（默认：best） |
| `--audio <id\|best>` | 音频流（默认：best，即视频有配音版本时它自己的音轨） |
| `--name <file>` | 输出名称，扩展名可选；不指定时文件以视频的标题命名，与图形界面中一样 |
| `--start <t>` `--end <t>` | 裁剪，例如 `3`、`3:00` 或 `1:02:03` |
| `--dir <folder>` | 保存位置 |
| `--connections <N>` | 本次运行中每条流的连接数（1：yt-dlp 自带的下载器；默认：设置中的值） |
| `--no-embed` | 本次运行不写入封面、标签或章节（默认沿用图形界面的 **add cover, tags and chapters** 设置；对所有命令都有效） |

示例：`ytd get https://www.youtube.com/watch?v=jNQXAC9IVRw --kind audio --start 3 --end 0:10`

按 Ctrl-C 会取消下载并删除未下载完的文件。

在总是掉线的线路上，下载会从未下载完的文件重新运行，与图形界面中一样（见上文的 **总是掉线的线路，就等它过去**），视频页面会在 2、4、8 秒后重新读取。

## 各项内容的存放位置

- **下载：**保存在 `Downloads/ytd`，或者当那里已经有一个名为 `ytd` 的文件（例如命令行版）时，保存在 `Downloads/ytd-downloads`。可以通过链接输入框下方的文件夹更改，或者在命令行版中用 `--dir` 更改。
- **未完成的下载：**每个下载都把未下载完的文件保存在下载文件夹中 `.ytd-parts` 下的自己的文件夹里。停止或移除只会删除那个文件夹；已完成的文件绝不会被动到。
- **设置、任务列表和工具：**
  - Windows：`%APPDATA%\ytd`
  - macOS：`~/Library/Application Support/ytd`
  - Linux：`~/.config/ytd`

## 从源代码构建

需要 Rust 1.85 或更新版本。

```bash
cargo run                                  # 命令行版（此分支上为 ytd-mt）
cargo run --features gui --bin ytd-gui-mt  # 图形界面版
cargo test --all-features
```

在 Linux 上，图形界面需要 `libgtk-3-dev libxkbcommon-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev`。

Linux 的发布文件是在较新的 Ubuntu 上构建的，需要较新的 glibc：图形界面需要 2.43 或更新版本，所以在较旧的发行版（例如 Ubuntu 24.04，glibc 2.39）上无法启动（`version 'GLIBC_2.43' not found`）。请在这样的系统上从源代码构建；这样它就会链接到电脑自己的 glibc。

## 负责任的使用

ytd 是一个基于 yt-dlp 的通用工具。请只下载你有权下载的内容：你自己上传的内容、采用允许下载的许可协议的视频（例如 Creative Commons），或者权利人允许你保存的内容。

- 保存视频供个人离线观看仍然可能违反网站的使用条款。例如，YouTube 的条款只允许在 YouTube 提供下载按钮或链接的地方进行下载。各国的版权法也不相同，所以请查清你所在地区适用哪些规定。
- 不要用 ytd 重新分发、重新上传或出售他人的内容，也不要用它绕过付费墙。它不会解密受 DRM 保护的媒体。
- YouTube 登录会发送你自己浏览器中的 YouTube cookies，因此下载是以你的账号进行的，YouTube 的条款也适用于这个账号。

ytd 与 YouTube、Google、yt-dlp、FFmpeg 和 Deno 没有关联。它按原样提供，不作任何担保，其作者对它被如何使用不承担责任；参见[许可证](LICENSE)。

## 许可证

[ISC](LICENSE)

## Star 历史

[![Star History 图表](https://api.star-history.com/svg?repos=danted4/ytd&type=Date)](https://star-history.com/#danted4/ytd&Date)
