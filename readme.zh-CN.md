# ytd-mt &nbsp;  &nbsp; <a href="#linux"><img src="docs/os-linux.svg" alt="Linux" width="28" height="28" align="absmiddle"></a>

[English](readme.md) | **中文（简体）** | [हिन्दी](readme.hi.md) | [Русский](readme.ru.md) | [Español](readme.es.md) | [العربية](readme.ar.md) | [Bahasa Indonesia](readme.id.md)

**桌面视频下载器，带可自定义的图形界面和命令行工具**，基于 [yt-dlp](https://github.com/yt-dlp/yt-dlp) 和 [ffmpeg](https://ffmpeg.org)。粘贴链接，看看预览，选好要的内容，然后随时关注下载队列。

![琥珀色主题下的 ytd-gui-mt：队列里一部影片的视频正用四条连接下载，每条连接各显示自己的速度，上面一行是已下完的音轨](docs/queue-mt.png)

> [!NOTE]
> **这是 [danted4/ytd](https://github.com/danted4/ytd) 的分叉版本，名字 ytd-mt 取自它的程序（`ytd-mt` 和 `ytd-gui-mt`）。**原程序在那里。这个页面先介绍分叉版本新增了什么、怎么获取，后面是 ytd 基础包的使用手册，分叉版本加的内容已经写进手册里。

## 这个分叉版本新增了什么

### 每条流用多条连接下载

这个构建版本（名为 `-mt`）里，每条 https 流都由 [aria2c](https://github.com/abcfy2/aria2-static-build) 用多条连接下载，连接数就是设置 → downloads → **connections per download**（每个下载的连接数）里设定的上限：可选 1 到 16，不改就是 4；1 表示用 yt-dlp 自带的下载器；命令行版里是 `--connections N`。每个请求大约 4 MiB。所以某条连接断了或变慢，只会拖住它自己的那个分片，其他连接照常下载；下次运行时，就从已经下好的分片接着下。第一次使用时，aria2c 会和其他工具装在一起。在一条线路上实测，这条线路会在每条连接传到 6 MiB 后把它切断：四条连接 9 秒下完一个 64 MiB 的文件，yt-dlp 自带的下载器则要 147 秒。线路正常时，它并不更快。剪辑不拆分；macOS 上什么都不拆分（没有适用于它的 aria2c 构建）。

队列里任务的那一行会显示各条连接在做什么：

- 文件的分片图，已下载的分片会亮起来；
- 允许的连接里用了几条（`4 connections`；服务器给的少时是 `1 of 4 connections`）；
- 每条连接的速度；
- 断开后有几条连接重新打开过（一条都没有时显示 `no reconnects`）。

速度和剩余时间都是按整个任务最近二十秒算的，合并时的两条流都算在内。连接一直开着却收不到数据，ytd 能发现：30 秒内一个字节都没收到，下载就从已有的分片重新开始。

![琥珀色主题下设置页的 downloads 标签页：同时下载数、每个下载的连接数（选的是 4）和封面开关](docs/settings-mt.png)

### 经得住糟糕线路的下载

- 流断了，yt-dlp 会重连，最多 20 次，两次之间等 1 到 10 秒（`reconnecting (3/20): connection reset`）。要是它最后还是放弃了，ytd 会从未下完的文件重新下载，任务显示 **retrying**（重试中），并写明原因和下一次尝试的时间。只有连续七次尝试一个字节都没收到，任务才会失败。
- 连接断了，ytd 会重新读取视频页面（分别在 2、4、8 秒后），而不是立刻失败。
- 以分片传输的视频，绝不会缺一片就保存。
- 任务等待期间 **pause**（暂停）和 **stop**（停止）照样可用，命令行版也一样。

### 每条音轨的语言

一个视频的音频可以有好几种语言，以前却没有任何说明，分不清哪条是哪种。现在，选择列表里、命令行的提示里、`ytd-mt formats` 的输出里，每条音频流末尾都带着自己的语言（`130 kbps · m4a · mp4a · German · 8.96 MB`）。卡片会写明音频有哪些语言（`audio: American English (original) · French · German · …`）。视频有配音版时，视频自带的音轨排在最前。队列里任务的那一行也显示语言（`MP3 · English`）。下载开始时，ytd 会按语言请求你选的那条音轨，因为 yt-dlp 每次读取页面都会给这类视频的音轨重新编号。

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

![卡片里展开的音频选项：影片的六条流，每条末尾都带着语言](docs/audio-mt.png)

### 一些小改进

- 文件名保留所有语言的文字。
- 以 snap 包安装的 Chromium（Ubuntu 的 snap 版）可以用于 YouTube 登录。
- readme 里写了在较旧的 Linux 发行版上怎么运行图形界面。

## 可自定义的图形界面

这些都可以在设置页（右上角的齿轮）或预览卡片上改：

- **appearance**（外观）：五款配色主题任选一个（红、绿、琥珀、蓝、紫）；在 macOS 上还可以调主题色给磨砂窗口染色的深浅。
- **downloads**（下载）：同时运行几个下载（1 到 4）、**connections per download**（每个下载的连接数：1、2、4、8 或 16），以及要不要给文件写入封面、标签和章节。
- **each download**（每个下载）：文件夹；MP4、MP3、仅视频或单个文件；每条流的质量和语言；文件名；以及剪辑。
- **YouTube sign-in**（YouTube 登录）：YouTube 要求你确认自己不是机器人时，用哪个浏览器的账号，或者用一个 cookies.txt 文件。
- **updates**（更新）：各工具的版本，以及 **update tools**（更新工具；这个构建版本不会自我更新）。

队列可以搜索，每一行都能暂停、继续、停止、打开或移除。列表在多次运行之间保留。

![琥珀色主题下的 ytd-gui-mt：Big Buck Bunny 的预览和它的视频、音频选项，每条流末尾都带着语言；下面的队列里，影片的视频正用四条连接下载，上面是两个已完成的行](docs/gui-mt.png)

截图使用 Blender Studio 的开源电影（Creative Commons）。

## 获取这个分叉版本

**Linux，x86_64。**[最新发布版本](https://github.com/PurrSir/ytd-mt/releases/latest)里有编译好的程序：

| 文件 | 说明 |
|---|---|
| `ytd-mt_4.1.12-mt_amd64.deb` | 给 Debian 和 Ubuntu 用：两个程序加一个菜单项。用 `sudo apt install ./ytd-mt_4.1.12-mt_amd64.deb` 安装，还会把图形界面需要的库一起装上 |
| `ytd-mt-4.1.12-mt-linux-x86_64.tar.gz` | 给其他任何发行版用：同样的两个程序、菜单项和 `install.sh`（它会帮你把它们复制到 `~/.local`） |
| `ytd-mt`、`ytd-gui-mt` | 逐个提供的程序 |
| `SHA256SUMS` | 以上所有文件的校验和 |

**运行环境。**x86_64 上的 Linux，glibc 2.35 或更新版本（只有命令行版在 2.34 上也能运行）：Ubuntu 22.04 及以后、Linux Mint 21 及以后、Debian 12 及以后、Fedora 36 及以后，以及滚动更新的发行版。Ubuntu 20.04、Debian 11、RHEL 8 或更老的版本上不能运行，32 位和 ARM 机器、Alpine、macOS、Windows 上也不能。它是在 Ubuntu 24.04 上构建和测试的，命令行版还用 Ubuntu 22.04 的 libc 启动过。glibc 比 2.39 旧时，每次启动系统都会打印一行信息，说找不到弱版本 `GLIBC_2.39`；这没什么危害。图形界面需要 OpenGL 和几个 X 库（`libgl1`、`libegl1`、`libx11-6`、`libx11-xcb1`、`libxi6`、`libxcursor1`、`libxrender1`、`libxkbcommon0`、`libxkbcommon-x11-0`、`libwayland-client0`、`libwayland-egl1`），每个桌面环境都有这些库。

软件包里只有这两个程序。第一次运行时，ytd-mt 会自己下载 yt-dlp、ffmpeg、deno 和 aria2c，每个都对照发布者的校验和检查过，和原版一样。

**其他系统，或较旧的发行版：**从源代码构建（需要 Rust 1.85 或更新版本；Linux 上图形界面还需要 GTK 3；见[从源代码构建](#从源代码构建)）：

```bash
git clone --branch multi-thread https://github.com/PurrSir/ytd-mt.git
cd ytd-mt
cargo build --release --locked --bin ytd-mt
cargo build --release --locked --features gui --bin ytd-gui-mt
```

生成的程序是 `target/release/ytd-mt` 和 `target/release/ytd-gui-mt`。它们从不自我更新（更新会把它们换成普通的 ytd）。它们和普通的 ytd 共用设置、cookies 和队列，所以别同时运行两者。下文中的 `ytd` 指的是 `ytd-mt`，`ytd-gui` 指的是 `ytd-gui-mt`。

分叉版本的分支：`multi-thread` 就是这个构建版本；`fixes` 是原程序，沿用原来的名字，带上了[经得住糟糕线路的下载](#经得住糟糕线路的下载)和[一些小改进](#一些小改进)两节所讲的内容；`main` 跟随原版。

## ytd 基础包使用手册

| 平台&nbsp;/&nbsp;系统 | 如何获取 | 备注 |
|---|---|---|
| <img src="docs/os-linux.svg" alt="Linux" width="22" height="22" align="absmiddle">&nbsp;**[Linux](#linux)** | [最新发布版本](https://github.com/danted4/ytd/releases/latest)：`ytd-gui-x86_64-unknown-linux-gnu`（图形界面版）、`ytd-x86_64-unknown-linux-gnu`（命令行版） | x64；图形界面需要 GTK&nbsp;3 |
| **[Windows](#windows)** | [最新发布版本](https://github.com/danted4/ytd/releases/latest)：`ytd-gui-x86_64-pc-windows-msvc.exe`（图形界面版）、`ytd-x86_64-pc-windows-msvc.exe`（命令行版） | Windows 10/11，x64 |
| **[macOS](#macos)** | [最新发布版本](https://github.com/danted4/ytd/releases/latest)：`ytd-gui-<arch>-apple-darwin.app.zip`（图形界面版）、`ytd-<arch>-apple-darwin`（命令行版）；`aarch64` 或 `x86_64` | Apple silicon 和 Intel |

**ytd 图形界面**

![紫色主题下的 ytd 图形界面：顶部是带粘贴按钮的空链接输入框和下载文件夹，中间是带格式选项的视频预览，下面是队列，一个下载正在运行，一个已完成](docs/gui-4.1.12.png)

<table>
   <tr>
   <th>
      队列（phosphor 主题）
   </th>
   </tr>
   <tr>
   <td>
      <img src="docs/queue-4.1.0.png" alt="绿色 phosphor 主题下的队列，带搜索框：一个下载已暂停，三个已完成">
   </td>
   </tr>
   <tr>
   <th>
      设置（紫色主题）
   </th>
   </tr>
   <tr>
   <td>
      <img src="docs/settings-4.1.0.png" alt="紫色主题下的设置页：外观、下载、YouTube 登录和更新这几个标签页，以及配色主题和 macOS 的窗口色调">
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

截图使用 Blender Studio 的开源电影（Creative Commons）。

## 前置条件

- **什么都不用装。**第一次运行时，ytd 会把 yt-dlp、ffmpeg 和 deno（yt-dlp 用于 YouTube 的 JavaScript 运行时）下载到自己的文件夹里。每个文件都会对照发布者的 SHA-256 校验和检查一遍。
- **ffmpeg 永远用 ytd 自己的那份：**即使电脑上已经装了 ffmpeg（在 PATH 里，或是用 `brew install ffmpeg` 装的），ytd 也会装自己的一份，这样每台电脑上合并和剪辑用的都是同一个构建版本。macOS 上，它来自 ytd 的静态构建版本（[danted4/ffmpeg-macos](https://github.com/danted4/ffmpeg-macos)，GPL）；Windows 和 Linux 上，来自 [FFmpeg-Builds/FFmpeg-Builds](https://github.com/FFmpeg-Builds/FFmpeg-Builds) 滚动更新的 `latest` 发布版本（以前叫 BtbN/FFmpeg-Builds）。只有在 ytd 自己的那份装好之前，或者安装失败期间（比如离线），ytd 才会用电脑上已有的 ffmpeg，而且它会说明这一点。

## Windows

1. 打开[最新发布版本](https://github.com/danted4/ytd/releases/latest)。
2. 下载图形界面版和/或命令行版：
   - 图形界面版：`ytd-gui-x86_64-pc-windows-msvc.exe`
   - 命令行版：`ytd-x86_64-pc-windows-msvc.exe`
3. 双击图形界面版的 `.exe`，或者在 PowerShell 或命令提示符里运行命令行版。

> [!IMPORTANT]
> Windows SmartScreen 常常弹出 **Windows protected your PC**（Windows 已保护你的电脑），因为这些构建版本没有代码签名。`.exe` 本身没出问题，是 SmartScreen 把它拦住了。
>
> | ⚠️ | 请照这样做，否则应用**永远启动不了** |
> |---:|:---|
> | 1️⃣ | 点击 **More info**（更多信息） |
> | 2️⃣ | 点击 **Run anyway**（仍要运行） |

如果资源管理器还是拦着这个文件：右键点击它 → **Properties** → 勾选 **Unblock**（解除锁定）→ **OK**，然后再运行一次。

## macOS

1. 打开[最新发布版本](https://github.com/danted4/ytd/releases/latest)，下载适合你的 Mac 的文件（Apple silicon 用 `aarch64`，Intel 用 `x86_64`）：
   - 图形界面版：`ytd-gui-<arch>-apple-darwin.app.zip`，或者单独的二进制文件 `ytd-gui-<arch>-apple-darwin`
   - 命令行版：`ytd-<arch>-apple-darwin`
2. **图形界面版：**双击 `.app.zip` 解压出 **`ytd.app`**，然后把它拖进 **Applications**。这些构建版本没有签名，所以要先清除 GitHub 下载的文件自带的隔离标记：

   ```bash
   xattr -dr com.apple.quarantine /Applications/ytd.app
   open /Applications/ytd.app
   ```

   如果 macOS 还是拦着它（“Apple cannot check it for malicious software”）：右键点击 **ytd** → **Open** → **Open**，或者前往 **System Settings → Privacy & Security** → **Open Anyway**（仍要打开）。

3. **命令行版**（或者图形界面版的单独二进制文件）：

   ```bash
   chmod +x ytd-aarch64-apple-darwin
   xattr -d com.apple.quarantine ytd-aarch64-apple-darwin
   ./ytd-aarch64-apple-darwin
   ```

开启自动更新后，从 4.1.2 版起 `ytd.app` 会就地自我更新（它会替换自己的二进制文件、写入新版本号，再重新给应用签名）。4.1.1 及更早的版本只会提示有新版本，所以要手动装一次 4.1.2。要先把 `ytd.app` 移到 Applications：从 Downloads（或者从你没有写入权限的文件夹）里运行的应用，只会提示有更新。

## Linux

1. 打开[最新发布版本](https://github.com/danted4/ytd/releases/latest)。
2. 下载图形界面版和/或命令行版：
   - 图形界面版：`ytd-gui-x86_64-unknown-linux-gnu`
   - 命令行版：`ytd-x86_64-unknown-linux-gnu`
3. 给它们加上可执行权限：

   ```bash
   chmod +x ytd-gui-x86_64-unknown-linux-gnu ytd-x86_64-unknown-linux-gnu
   ```

4. **仅图形界面版：**安装 GTK 3 和 xcb 库。Debian/Ubuntu 上：

   ```bash
   sudo apt install libgtk-3-0 libxkbcommon0 libxcb-render0 libxcb-shape0 libxcb-xfixes0
   ```

   命令行版不需要这些。

5. 运行 `./ytd-gui-x86_64-unknown-linux-gnu` 或 `./ytd-x86_64-unknown-linux-gnu`。

### 校验和

每个发布版本里的 `SHA256SUMS` 列出了每个文件的校验和。运行 ytd 不需要 Rust；从源代码构建的方法见[从源代码构建](#从源代码构建)。

## 图形界面

1. 粘贴视频链接并按 Enter，或者点击 **fetch**（获取）。也可以点击空链接输入框末尾的剪贴板图标：它会从你复制的内容里找到第一个链接，粘贴进去，马上开始获取。
2. 看看预览：缩略图、标题、频道、时长和链接（点击链接可以复制）。链接会从输入框移到预览里，输入框就空出来，可以输入下一个了。
3. 选择要下载的内容：
   - **MP4**：视频和音频合并成一个 mp4（推荐）
   - **MP3**：只要音频，转成 mp3
   - **VIDEO**：只要视频，不带音频
   - **FILE**：一条本身就同时有视频和音频的流（质量往往较低）

   文件会带上视频的封面、标题、频道、日期、链接和章节，这样音乐和视频播放器就能显示它们。封面只写入 MP4 和 MP3（webm 放不下封面），剪辑过的片段不带章节。可以在设置 → **downloads** 里关掉。
4. 选好质量，想改文件名就改一下，需要的话再设剪辑的起止时间。

   每条音频流都在行末标出自己的语言（`130 kbps · m4a · mp4a · German · 8.96 MB`），标题下面写着这个视频的音频有哪些语言（`audio: American English (original) · French · German · …`）。视频有配音版时，音频选项里视频自带的音轨排第一，后面才是配音的。下载开始时，ytd 会按语言请求你选的那条音轨（yt-dlp 每次读取页面都会给这类音轨重新编号）。队列里任务的那一行也显示语言（`MP3 · English`），搜索也能搜到。只知道视频自带音轨的语言时，卡片会改显示 `language: …`。
5. 点击 **add to queue**（加入队列），或者点击 **dismiss**（放弃）丢掉这个预览。

你不输入名字的话，文件就按视频标题命名：不管是什么语言，字母和数字全部保留（`Как заваривать чай — 60 секунд` 会变成 `Как-заваривать-чай---60-секунд`），其他字符一律变成 `-`，后面再加上日期和时间。标题长到文件名放不下时，会在一个字母的末尾截断。你自己输入的名字会保留空格和标点；只有在某些系统上文件名不能包含的字符（`< > : " / \ | ? *`）会变成 `-`。

输入框里一有文字，剪贴板图标就变成 **×**。点它（或者按 Esc）会清空输入框，并取消正在加载或已经失败的链接。已经显示出来的预览会留着，直到你把它加入队列、把它放弃，或者获取了另一个能加载出来的链接。

链接输入框下面显示的文件夹就是下载保存的位置。点它可以换一个。已经在队列里的下载，还是用原来的文件夹。

队列：

- 队列为空时，窗口中间只显示一行文字。
- 下载并行进行，最多到设置里的上限（默认 2）。
- **这是多线程构建版本（`-mt`）。**aria2c 下载每条流时用几条连接，由设置 → downloads → **connections per download** 决定（不改就是 4；1 表示用 yt-dlp 自带的下载器）。每个请求大约 4 MiB，所以某条连接断了或变慢，只会拖住它自己的那个分片，其他连接照常下载。流拆分下载时，它所在的那一行会显示：文件的分片图（每列代表几个分片，下好的会亮起；文件从左边开始）、允许的连接里用了几条（`4 connections`；服务器给的少时是 `1 of 4 connections`）、有多条连接时每条的速度，以及断开后有几条连接重新打开过（一条都没有时显示 `no reconnects`）。速度和剩余时间都是按整个任务最近二十秒算的，合并时的两条流都算在内，并且标明是估算值（`eta ~1 minute 52 seconds`）。连接一直开着却一个字节都不来，30 秒后这次运行就会从已有的分片重新开始，和连接断开后一样。第一次使用时，aria2c 会和其他工具装在一起。剪辑不拆分。这个构建版本从不自我更新，并且和普通的 ytd 共用设置、cookies 和队列，所以别同时运行两者。
- 新的下载在 yt-dlp 读取视频页面时显示 **starting**（启动中），带一条来回滑动的进度条；然后显示 **downloading**（下载中）和进度。剪辑的下载在结束前没有确定的文件大小，所以进度条一直滑动。如果音频比视频短（ffmpeg 给一段较长的剪辑重新编码时，YouTube 可能会断开连接），ytd 会把文件改名为 `"<name> (short audio)"`，再下载一次。如果第二个文件同样被截短，说明视频本身的音频就是短的：ytd 保留第二个文件，删掉带标记的那个。否则任务以这个原因失败，并以带标记的名字保留较长的那个文件，再把任务试一次就会重新下载它。ffmpeg 处理文件期间显示 **merging**（合并中）和 **converting**（转换中），接着写入封面和标签时显示 **embedding**（嵌入中）。封面加不上，文件就不带封面保存，它那一行显示 **saved without cover**（已保存，但没有封面）；标签加不上，文件就什么也不加，直接保存（**saved without cover, tags or chapters**）。
- **pause**（暂停）会留下未下完的文件，**resume**（继续）从它接着下。**stop**（停止）会取消下载并删除未下完的文件。
- **连接反复断开时的重试。**连接断了，yt-dlp 会自己重连：试 20 次，每次之间等 1 到 10 秒，这一行显示 **reconnecting (3/20): connection reset**。要是它还是放弃了，任务就显示 **retrying**，给出原因和下一次尝试的时间（先等 5 秒，然后是 10、20、40、60、60 秒），yt-dlp 会从未下完的文件重新跑。只要有一次尝试多收到了字节，这些等待就从头算起，所以每隔几分钟断一次的线路也能把下载跑完。只有连续七次尝试一个字节都没收到，任务才会失败，这时它会显示原因，以及试了多久。任务等待期间 **pause**（暂停）和 **stop**（停止）可用。视频本身的问题（私有、已删除、没有这种格式）不会重试。ytd 读取链接页面时连接断了，也会照样再试（分别在 2、4、8 秒后）。

以分片传输的视频（HLS、DASH）绝不会缺一片就保存。某个分片下不下来时，任务会失败，再从那个分片重新开始，而不是让 yt-dlp 跳过它、把缺了这一片的文件下完。
- **search**（搜索）会按标题、链接、文件夹、类型、日期或状态筛选列表。按 Esc 清空。
- 点击标题打开它所在的文件夹。列表在多次运行之间保留。

顶栏：

- 标题是 **ytd**，后面是版本号和 **by danted4**。点 **ytd** 回到下载界面，点版本号打开它在 GitHub 上的发布页面，点 **danted4** 打开作者的 GitHub 主页。
- 有对勾就表示工具已就绪。
- **auto-update**（自动更新，默认关闭）让 ytd 和它的工具通过 GitHub Releases 保持最新。新版本下载时会有一条带进度的浮动提示。然后出现一条横幅，提供 **restart now**（立即重启：正在进行的下载会暂停，重启后仍是暂停状态；macOS 上应用就地重启，保留 Dock 图标）或 **later**（稍后：新版本到下次启动才运行）。
- 齿轮打开设置页。设置有四个标签页：
  - **appearance**：配色主题；在 macOS 上还有 **window tint**（窗口色调，即主题色给磨砂窗口染色的深浅；全屏时锁定为 100%）
  - **downloads**：同时下载数，以及 **add cover, tags and chapters**（添加封面、标签和章节；默认开启）
  - **YouTube sign-in**：见下文
  - **updates**：自动更新、各工具的版本、**update tools**（更新工具）和 **open tools folder**（打开工具文件夹）。按下 **update tools**，它会去问 GitHub，只下载缺失的工具（缺 ffprobe 也算）和落后于最新发布版本的工具；否则它会告诉你都已是最新。在 Windows 和 Linux 上，ffmpeg 的构建版本一满 30 天就算落后，因为发布者每天都出新版。要修复损坏的工具，在 **open tools folder** 里把它删掉，再按 **update tools**，或者运行 `ytd tools update --force`。
- 底部有一条细栏，链接到 **GitHub**（issues 页面，用来报告问题）和 ytd 的 **Discord** 服务器（一个谁都能加入的邀请，用来讨论 ytd）。浮动提示显示在它的上方。

macOS 上窗口是磨砂玻璃效果，和 torrenter 一样。Windows 和 Linux 上保持不透明。

### “Sign in to confirm you're not a bot”

YouTube 有时会要求一台电脑证明自己不是机器人，下载量很大之后尤其如此。这时 ytd 会显示 **YouTube wants a signed-in browser**（YouTube 需要已登录的浏览器），并列出你电脑上装了哪些浏览器：

- 选一个你用来访问 YouTube 的浏览器。ytd 会从该浏览器在磁盘上的配置文件里读取它的 YouTube cookies（不会打开浏览器窗口），并且只发给 YouTube：指向其他站点的链接永远拿不到这些 cookies。
- 每个选项在保存之前 ytd 都会先测试。不通过的话，ytd 会说明原因和接下来该做什么（比如：叫你关掉浏览器，或者告诉你这个浏览器对 cookies 做了加密）。
- **import cookies.txt…**（导入 cookies.txt）对任何浏览器都管用：用浏览器里的 cookies.txt 扩展把 youtube.com 的 cookies 导出成 Netscape（cookies.txt）格式，再选中这个文件。
- 要更改或停用，在设置 → **YouTube sign-in** 里操作。

支持的浏览器：Firefox、Chrome、Edge、Brave、Opera、Vivaldi、Chromium、Safari 和 Whale。各系统上会要求什么：

- **macOS：**Chrome、Edge、Brave 以及其他 Chromium 系浏览器把 cookies 的密钥存在钥匙串里，所以 ytd 第一次读取它们时，macOS 会要求输入登录密码。选 **Always Allow**（始终允许）。选 **Allow**（允许）的话，每个视频都会再问一次，因为每次获取和下载都要重新读取 cookies。Safari 的 cookies 则需要给 ytd 开启 Full Disk Access（完全磁盘访问权限；在 System Settings → Privacy & Security 里设置）。Firefox 什么都不用。
- **Windows：**Chrome 等 Chromium 系浏览器运行时会锁住自己的 cookie 文件（有的浏览器关掉窗口后还留在系统托盘里运行），而且新版本还给 cookies 加了密，只有浏览器自己能读。关掉浏览器能解除锁定，但解决不了加密。用 Firefox 或 cookies.txt 文件就可以。
- **Linux：**Chromium 系浏览器把密钥存在桌面的密钥环里（GNOME Keyring 或 KWallet），它可能会要求解锁。以 snap 包安装的 Chromium（Ubuntu 的 snap 版）把配置文件放在 `~/snap` 下，ytd 会告诉 yt-dlp 它们在哪。

导出 cookies.txt 的那个浏览器一刷新会话 cookies，导出的文件就失效了，而 YouTube 经常刷新。想要一份能用得久的，就从一个没别的东西在用的会话里导出：打开一个隐私窗口，登录 YouTube，访问 `youtube.com/robots.txt`，导出 cookies，然后不退出登录，直接关掉这个隐私窗口。

## 命令行

```text
ytd                      交互式提问（URL、类型、质量、名称、剪辑）
ytd get <url> [options]  不提问，直接下载
ytd formats <url>        列出视频提供的格式，每种都带语言
ytd tools [status|install|update [--force]]
ytd cookies [status|browser <name>|file <path>|off]
```

`ytd tools update` 只下载落后于最新发布版本的工具；`--force` 会把它们全部重新安装。

每条命令都会先安装 ytd 缺的工具，包括 ytd 自己的 ffmpeg。装不了的时候（离线，或者 GitHub 被屏蔽），每条命令都会再试一次，等连接超时。之后才带着警告继续，改用电脑上已经装好的 ffmpeg。

`ytd cookies browser firefox`（或者 `file cookies.txt`）会测试这个浏览器的 YouTube 登录，能用的话以后就一直用它。只想用一次的话，给任何命令加上 `--cookies-from <browser>` 或 `--cookies <file>`。

`ytd get` 的选项：

| 选项 | 含义 |
|---|---|
| `--kind merged\|audio\|video\|single` | 要下载的内容（默认 `merged`） |
| `--video <id\|1080p\|best>` | 视频流（默认：best） |
| `--audio <id\|best>` | 音频流（默认：best，也就是有配音版时视频自带的那条音轨） |
| `--name <file>` | 输出文件名，扩展名可省略；不指定时按视频标题命名，和图形界面一样 |
| `--start <t>` `--end <t>` | 剪辑，例如 `3`、`3:00` 或 `1:02:03` |
| `--dir <folder>` | 保存位置 |
| `--connections <N>` | 本次运行每条流的连接数（1：yt-dlp 自带的下载器；默认：设置里的值） |
| `--no-embed` | 本次运行不写入封面、标签和章节（默认沿用图形界面的 **add cover, tags and chapters** 设置；对所有命令都有效） |

示例：`ytd get https://www.youtube.com/watch?v=jNQXAC9IVRw --kind audio --start 3 --end 0:10`

按 Ctrl-C 会取消下载并删除未下完的文件。

线路老是断的时候，ytd 会从未下完的文件重新运行下载，和图形界面里一样（见上文 **连接反复断开时的重试**），并且会在 2、4、8 秒后重新读取视频页面。

## 文件的存放位置

- **下载：**存在 `Downloads/ytd`；如果那里已经有一个叫 `ytd` 的文件（比如命令行版），就存到 `Downloads/ytd-downloads`。可以用链接输入框下面的文件夹更改，或者在命令行版里用 `--dir` 更改。
- **未完成的下载：**每个下载都有自己的文件夹，放在下载文件夹下的 `.ytd-parts` 里，未下完的文件都存在那里。停止或移除只会删掉那个文件夹；已完成的文件从不碰。
- **设置、任务列表和工具：**
  - Windows：`%APPDATA%\ytd`
  - macOS：`~/Library/Application Support/ytd`
  - Linux：`~/.config/ytd`

## 从源代码构建

需要 Rust 1.85 或更新版本。

```bash
cargo run                                  # 命令行版（此分支上是 ytd-mt）
cargo run --features gui --bin ytd-gui-mt  # 图形界面版
cargo test --all-features
```

在 Linux 上，图形界面需要 `libgtk-3-dev libxkbcommon-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev`。

Linux 的发布文件是在较新的 Ubuntu 上构建的，需要较新的 glibc：图形界面需要 2.43 或更新版本，所以在 Ubuntu 24.04（glibc 2.39）这样的旧发行版上启动不了（`version 'GLIBC_2.43' not found`）。在这种情况下请从源代码构建，这样它链接的就是电脑自己的 glibc。

## 合理使用

ytd 是基于 yt-dlp 的通用工具。请只下载你有权下载的内容：你自己上传的内容、采用允许下载的许可的视频（比如 Creative Commons），或者权利人允许你保存的内容。

- 把视频存下来自己离线看，也可能违反网站的使用条款。比如 YouTube 的条款只允许在 YouTube 提供了下载按钮或链接的地方下载。各国的版权法也不一样，请查清楚你所在地区适用哪些规定。
- 不要用 ytd 二次分发、重新上传或出售他人的内容，也不要用它绕过付费墙。它不会解密受 DRM 保护的媒体。
- YouTube 登录发送的是你自己浏览器里的 YouTube cookies，所以下载是以你的账号进行的，YouTube 的条款对这个账号同样适用。

ytd 与 YouTube、Google、yt-dlp、FFmpeg 和 Deno 没有关联。它按原样提供，不作任何担保，作者对它的使用方式不承担责任；见[许可证](LICENSE)。

## 许可证

[ISC](LICENSE)
