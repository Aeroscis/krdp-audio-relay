**中文** | [English](./docs/README.en.md)

# KRdp Audio Relay (`krdp-audio-relay`) — 局域网低延迟远程音频

仓库：<https://github.com/aeroscis/krdp-audio-relay>（产品/界面显示名：KRdp Audio Relay；
二进制、crate、配置目录、socket、虚拟 sink 与环境变量等内部标识也统一为 `krdp-audio-relay*` /
`krdp_audio_relay*`；两个 GUI 的 App ID 分别为 `org.aeroscis.krdpaudio.sender` 与
`org.aeroscis.krdpaudio.receiver`）。

KRdp（KDE 的 RDP 服务端）目前不支持 RDP 音频重定向（KDE bug 491295），所以通过 KRdp
访问 KDE Plasma 时远端没有声音。本项目提供一个独立于 KRdp / RDP 的局域网音频通道：
Linux 端把某个音频输出设备（推荐常驻虚拟 sink）的声音以 Opus 10 ms 帧经 TCP 发给对端，
对端（Windows / Linux）用很小的原生进程播放，并带 NSH 原生托盘/设置界面。
发送端拆成 **三个独立进程**：无头发送 daemon、发送端配置 GUI、接收端 GUI；发送配置 GUI
与接收 GUI 不合并（Linux 本地回环就是同时启动这三个进程）。
两个 GUI 图标沿用 KRdp 的显示器主题（KRdp 的桌面入口 `org.kde.krdpserver.desktop` 使用 `krfb` 图标：
深色显示器边框 + 蓝色屏幕 + 白色连接点）；我们的版本把屏幕内容换成白色音频波形，保持主题相近但
不照搬：发送端蓝色屏幕 + 右上角小喇叭角标（3 道声波），接收端青绿色屏幕 + 右上角小耳机角标。
界面语言是窗口右上角的**下拉框**，按顺序提供 中文、English、日本語、Deutsch、Français、Italiano、
Español、한국어 8 种；未手动选择过时启动按系统 locale 自动选择（`LANG`/`LC_ALL`/`LANGUAGE`），手动选择保存到
`~/.config/krdp-audio-relay/ui.json`（并标记为用户显式选择），窗口标题随之切换；窗口标题与正文左上角大标题一致，格式为
`KRdp Audio Relay · 发送端` / `KRdp Audio Relay · 接收端`（英文 `KRdp Audio Relay · Sender` / `· Receiver`）。

```
应用 ──► PipeWire sink "krdp_audio_relay" (KRdp Audio Relay (Remote))
                │ monitor
                ▼
        krdp-audio-relayd  (Linux, 无头发送 daemon, 进程 1)
          capture: libpulse-simple, 10 ms 帧
          encode : Opus 10 ms / 48 kHz / 立体声 / 128 kbps（可选 PCM）
          send   : TCP :47800（接收端主动连接）
           ▲                              │
           │ Unix socket + JSON           │ TCP :47800
           │（只做配置/状态读写）          ▼
  krdp-audio-relay-send-gui        krdp-audio-relay-recv-gui
  (Linux, 发送端配置 GUI, 进程 2)   (Windows / Linux, 接收端 GUI + 托盘, 进程 3)
                                      receiver engine: 小 jitter buffer（默认 40 ms）
                                      → WASAPI / PulseAudio
```

另有 `krdp-audio-relay-recv`（无头接收端命令行）用于纯脚本/回归测试，可替代接收端 GUI。

* 仅用于**可信局域网 / VPN**：明文传输，未做加密与公网穿透（设计决定：先不做公网）。
* 只转发**播放声音**（sink monitor），不采集麦克风。
* 虚拟 sink 常驻、但不改默认输出；把哪些应用路由给它完全由用户在系统混音器里决定。
  想同时本地和远程出声，可自行加 loopback；不路由就没有远程声音。
* 单接收端连接；连接断开后接收端自动重连。

## 目录

```
.github/workflows/ci.yml         GitHub Actions CI（Linux 测试/GUI 构建/.deb 冒烟 + Windows 构建；v* tag 自动建 GitHub Release）
CHANGELOG.md                        版本变更记录（Keep a Changelog 格式）
AGENTS.md                           仓库协作约定（Release 说明中文在前英文在后等）
Cargo.toml                          Rust workspace（core + CLI）
crates/krdp-audio-relay-core/             协议、Opus/PCM 编解码、Pulse/CPAL 后端、发送 daemon、接收引擎、IPC
crates/krdp-audio-relay-cli/              krdp-audio-relayd（发送 daemon）、krdp-audio-relay-recv（无头接收端）
ui-recv/                            NSH 接收端 GUI（Windows / Linux）：托盘 + 接收端控制
ui-send/                            NSH 发送端配置 GUI（Linux）：只通过 IPC 控制 daemon
contrib/pipewire/50-krdp-audio-relay.conf PipeWire 虚拟 sink 配置
contrib/systemd/krdp-audio-relayd.service systemd 用户服务
contrib/autostart/                  Linux 桌面自启动（发送端 / 接收端托盘）
contrib/applications/              两个 GUI 的 .desktop 入口（图标/窗口匹配用）
contrib/icons/                     发送端/接收端 PNG + SVG 图标
contrib/install-linux.sh            Linux 用户级一键安装脚本
contrib/build-deb.sh                Debian/Ubuntu .deb 打包脚本（模板在 contrib/debian/，输出到 dist/）
contrib/arch/PKGBUILD               Arch Linux 二进制包打包脚本（krdp-audio-relay-bin，复用 Release .deb）
contrib/build-windows.bat           Windows 接收端 GUI 构建脚本（release）
contrib/windows/installer.iss       Windows 安装包（Inno Setup）脚本
LICENSE-MIT / LICENSE-APACHE        许可证文本（MIT OR Apache-2.0）
audio_http.py                       旧的浏览器 HTTP 音频流方案（legacy，仅作备用）
```

## 文档

* [用户指南](docs/user-guide.md)（[English](docs/user-guide.en.md)）：安装、首次配置、两个 GUI 及设置页、配置项说明、命令行参考、开机自启机制、故障排查。
* [开发与架构文档](docs/development.md)（[English](docs/development.en.md)）：架构与进程模型、协议、自适应缓冲与漂移补偿算法、构建与测试、性能基准、打包、CI 与发版流程。
* [CHANGELOG.md](CHANGELOG.md)：版本变更记录（中文在前、English 在后）。

## 关键设计决定

| 项目 | 选择 |
|---|---|
| 语言 | **Rust**（核心 + NSH UI，全栈一种语言；NSH 是 Rust 原生 UI 框架） |
| 界面 | **NSH 0.9.0 原生界面，两个独立 app**：`krdp-audio-relay-recv-gui`（接收端 + 托盘，Windows/Linux）与 `krdp-audio-relay-send-gui`（发送端配置，仅 Linux）；8 种语言下拉框（中文/English/日本語/Deutsch/Français/Italiano/Español/한국어），KRdp 显示器主题图标（发送端蓝色屏+三波纹喇叭角标 / 接收端青绿色屏+耳机角标） |
| 进程模型 | **三个独立进程**：发送 daemon `krdp-audio-relayd` + 发送配置 GUI `krdp-audio-relay-send-gui` + 接收 GUI `krdp-audio-relay-recv-gui`；无头接收 CLI `krdp-audio-relay-recv` 另算。发送配置 GUI 与接收 GUI 不合并 |
| 传输 | **TCP**，发送端监听、接收端连接（不被 Windows 入站防火墙拦、便于以后套 SSH 隧道/TLS） |
| 编码 | 默认 **Opus** 10 ms、48 kHz 立体声、CBR 128 kbps；`--codec pcm` 可切 PCM s16le（调试/纯 LAN） |
| 缓冲 | 接收端自适应 jitter buffer（目标 `buffer_ms`，默认 40 ms）：缓冲液面低通滤波 + 整立体声帧 1 ms 交叉淡化滑步做时钟漂移补偿（±1000 ppm 可长期无欠载、无丢帧）；欠载后重新缓冲到目标再淡入、欠载边缘淡出；仅当缓冲超过 `目标 + 150 ms` 时才丢最旧整帧以限制延迟 |
| 发送端结构 | 无头 `krdp-audio-relayd`（systemd 用户服务）+ 独立 `krdp-audio-relay-send-gui` 前端，本地 Unix socket JSON 通信；GUI 可启停 daemon 服务 |
| 延迟显示 | 接收端每 1 s 通过 `KIND_STATS` 帧回传“播放缓冲 + 输出设备”延迟；发送端 GUI 显示“延迟（接收端）”，接收端 GUI 显示本地延迟；两端都不再显示帧数/字节数 |
| 虚拟 sink | 通过 PipeWire 配置常驻，不设默认；daemon 默认采集 `krdp_audio_relay.monitor`，可在发送端配置 GUI 改源 |
| 公网 | v1 不支持；需要时走 WireGuard / Tailscale / SSH 隧道，协议头预留升级空间 |

## 协议（v1，little-endian）

TCP 帧头 22 字节：

```
0   4   magic = "KRDA"
4   2   version = 1
6   1   kind: 1=HELLO, 2=AUDIO, 3=BYE, 4=STATS
7   1   codec: 1=Opus, 2=PCM s16le
8   4   seq (u32)
12  8   timestamp (u64，48 kHz 采样计数，帧首样本)
20  2   payload_len (u16)
22  n   payload
```

* `HELLO` payload（10 B）：`channels u8, frame_ms u8, sample_rate u32, bitrate u32`
* `AUDIO` payload：Opus 时为一帧 10 ms 数据包；PCM 时为 1920 B（480 帧 × 2 声道 × s16le）
* `STATS` payload（12 B，接收端→发送端）：`total_ms u32, queue_ms u32, device_ms u32`（小端），每秒一帧，用于发送端 GUI 显示对端延迟
* 帧大小固定 10 ms = 480 样本/声道，seq/timestamp 每帧递增

## Linux 使用

### 构建

```bash
cargo build --release --workspace
cargo build --release --manifest-path ui-recv/Cargo.toml    # 接收端 GUI（需要 gtk4 开发包 + NSH 0.9 crates）
cargo build --release --manifest-path ui-send/Cargo.toml    # 发送端配置 GUI（Linux，同上）
```

依赖：Rust（cargo）、`libpulse` 开发文件、`opus` 开发文件（`opusic-sys` 默认 bundled，用 CMake 构建
libopus）、`gtk4`（NSH Linux 后端）。当前 Arch 机器上这些都已具备。

### 一键安装（当前用户，无需 root）

```bash
./contrib/install-linux.sh
```

脚本会：构建并安装 `krdp-audio-relayd`、`krdp-audio-relay-recv`、`krdp-audio-relay-recv-gui`、
`krdp-audio-relay-send-gui` 到 `~/.local/bin`；
把 `50-krdp-audio-relay.conf` 装到 `~/.config/pipewire/pipewire.conf.d/`；安装并启用用户服务
`krdp-audio-relayd.service`；安装桌面自启动项 `krdp-audio-relay-recv-gui.desktop`、`krdp-audio-relay-send-gui.desktop`、两个 `.desktop` 入口和图标；
如果当前 PipeWire 还没有
`krdp_audio_relay` sink，则用 `pactl load-module module-null-sink` 立即加载（下次登录由 PipeWire 配置持久生效）。

### 构建 .deb 安装包（Debian / Ubuntu，系统级安装）

```bash
./contrib/build-deb.sh
# 产物：dist/krdp-audio-relay_0.2.0_amd64.deb
sudo apt install ./dist/krdp-audio-relay_0.2.0_amd64.deb   # 或 sudo dpkg -i ...
```

脚本会先构建 release 模式的 workspace 与两个 NSH GUI，然后按 Debian 包结构组装并打包：
`--skip-build` 可复用已有 release 二进制，`DEB_ARCH=arm64` 可覆盖架构；在有 `dpkg-deb` 的
Debian/Ubuntu 上直接用它打包，在没有 `dpkg-deb` 的发行版（例如 Arch）上自动回退为
`tar + python3` 的 ar 归档构建。安装包内容：

* `/usr/bin/`：`krdp-audio-relayd`、`krdp-audio-relay-recv`、`krdp-audio-relay-recv-gui`、`krdp-audio-relay-send-gui`
* `/usr/lib/systemd/user/krdp-audio-relayd.service`（postinst 中用 `systemctl --global enable` 启用）
* `/etc/pipewire/pipewire.conf.d/50-krdp-audio-relay.conf`（虚拟 sink，conffile）
* `/usr/share/applications/` 两个桌面入口、`/etc/xdg/autostart/` 两个托盘自启动项（conffile）
* `/usr/share/icons/hicolor/256x256/apps/` 两个图标
* `/usr/share/doc/krdp-audio-relay/`：中英文 README、copyright、`LICENSE-MIT`、`LICENSE-APACHE`

依赖：`libc6, libpulse0, libgtk-4-1`；推荐 `pipewire, pipewire-pulse | pulseaudio, systemd`。
卸载：`sudo apt remove krdp-audio-relay`。Arch 用户用下一节的 PKGBUILD；其他非 Debian 发行版可继续
用上面的 `install-linux.sh` 用户级安装。

### Arch Linux（PKGBUILD，pacman 系统级安装）

```bash
cd contrib/arch
makepkg -si                       # 自动下载对应版本 Release .deb 并构建/安装
```

`contrib/arch/PKGBUILD` 把 GitHub Release 的 `krdp-audio-relay_<version>_amd64.deb` 解包并以 Arch 包
`krdp-audio-relay-bin`（x86_64，`-bin` 表示二进制重打包）重新打包，由 pacman 记录文件、依赖与卸载
（`sudo pacman -R krdp-audio-relay-bin`）。
安装脚本会执行 `systemctl --global enable krdp-audio-relayd.service`（与 `.deb` 的 postinst 一致）；
当前会话立即启用请运行：

```bash
systemctl --user daemon-reload
systemctl --user enable --now krdp-audio-relayd.service
```

重启 PipeWire 或重新登录后虚拟 sink 生效。GitHub 下载困难时可先把 Release `.deb` 放到
`contrib/arch/`（保持同名），makepkg 会直接使用并校验 sha256。若之前运行过 `install-linux.sh`，
先移除 `~/.local/bin/krdp-audio-relay*`、`~/.config/systemd/user/krdp-audio-relayd.service`、
`~/.config/pipewire/pipewire.conf.d/50-krdp-audio-relay.conf`、`~/.config/autostart/krdp-audio-relay-*`
与 `~/.local/share/applications/org.aeroscis.krdpaudio.*` 及对应图标，避免用户级文件覆盖系统包内容。

依赖：`glibc libgcc libpulse cairo fontconfig glib2 graphene gtk4 harfbuzz pango systemd`；
可选（推荐）：`pipewire`、`pipewire-pulse`（或 `pulseaudio`）。

### 手动运行（不安装）

```bash
# 1) 当前会话里先有虚拟 sink（或把配置文件装入 pipewire.conf.d 后重启 PipeWire/重新登录）
pactl load-module module-null-sink sink_name=krdp_audio_relay \
  sink_properties="device.description=KRdp_Audio_Relay_(Remote)"

# 2) 进程 1：发送 daemon（默认监听 0.0.0.0:47800，采集 krdp_audio_relay.monitor）
./target/debug/krdp-audio-relayd

# 3) 在 Plasma 音量/混音器里把要转发的声音路由到 “KRdp Audio Relay (Remote)”

# 4) 进程 2：发送端配置 GUI（Linux，托盘常驻；关闭窗口隐藏到托盘，退出托盘菜单；退出不影响 daemon）
./ui-send/target/debug/krdp-audio-relay-send-gui

# 5) 进程 3：接收端 GUI（Windows / Linux，带托盘；本机回环用 127.0.0.1:47800）
./ui-recv/target/debug/krdp-audio-relay-recv-gui

# 可选：无头接收端 CLI（不启动接收 GUI 时用于纯命令行/脚本回环）
./target/debug/krdp-audio-relay-recv --host 127.0.0.1 --port 47800 --output krdp_audio_relay_out --stats-interval 1
```

> 注：`pipewire-pulse` 的 `module-null-sink` 会在空格处截断 `device.description`，所以运行时临时
> `pactl load-module` 的版本显示为 `KRdp_Audio_Relay_(Remote)`；安装 PipeWire drop-in 并重启
> PipeWire / 重新登录后由 `50-krdp-audio-relay.conf` 创建，显示为 `KRdp Audio Relay (Remote)`。

`krdp-audio-relayd` 参数：`--config PATH --socket PATH --bind ADDR --port PORT --source SOURCE --codec opus|pcm --bitrate BPS`。
配置文件默认 `~/.config/krdp-audio-relay/sender.json`；控制 socket 默认 `$XDG_RUNTIME_DIR/krdp-audio-relayd.sock`
（可用 `KRDP_AUDIO_RELAY_SOCKET`、`KRDP_AUDIO_RELAY_CONFIG_DIR` 等环境变量覆盖，见 `crates/krdp-audio-relay-core/src/config.rs`）。

`krdp-audio-relay-recv` 参数：`--host --port --output SINK --buffer-ms 40 --duration SECONDS --wav FILE --stats-interval 1`。

### GUI 说明（两个独立 GUI 进程）

**接收端 GUI（`krdp-audio-relay-recv-gui`，Windows / Linux）**
* 托盘图标（Plasma StatusNotifierItem）：左键显示主窗口；菜单含“显示主窗口 / 退出”。
* 关闭窗口只是隐藏到托盘，不会退出（托盘菜单“退出”才结束进程）。
* 填发送端地址 / 端口 / 预缓冲（10–500 ms，默认 40，带 `?` 说明），点“连接”。成功启动后配置保存到
  `~/.config/krdp-audio-relay/receiver.json`。
* **不提供输出设备填写**：声音固定播放到系统默认输出设备（`--output` 只保留在无头 CLI 里供测试/高级用途）。
* 只显示连接状态与延迟（播放缓冲 + 输出设备延迟，每 1 s 刷新）；不显示帧数、字节数、队列等内部计数。
* 右上角是**设置齿轮**按钮：设置页包含界面语言（中文、English、日本語、Deutsch、Français、Italiano、
  Español、한국어）、**开机自启（接收端）**开关，以及“关于”信息（软件版本号 `v0.2.0 · 接收端 GUI`、项目地址
  `https://github.com/Aeroscis/krdp-audio-relay`、界面框架、传输协议、许可证 MIT OR Apache-2.0 和功能说明）。
  切换语言立即生效并保存（`ui.json`），窗口标题、界面文字与托盘菜单随之更新。
* **开机自启（接收端）**：Linux 写入/隐藏 `~/.config/autostart/krdp-audio-relay-recv-gui.desktop`
  （`Hidden=true` 可覆盖 `/etc/xdg/autostart` 中的系统级自启动项）；Windows 写入/删除
  `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 下的 `KrdpAudioRelayReceiver`。设置页显示当前实际状态。
* 不包含任何发送端配置 / daemon 控制功能。

**发送端配置 GUI（`krdp-audio-relay-send-gui`，仅 Linux）**
* 独立托盘常驻进程（蓝色图标；左键显示主窗口，托盘菜单含“显示主窗口 / 退出”；关闭窗口只隐藏到托盘，
  退出请用托盘菜单；退出 GUI 不影响 daemon）。安装脚本同时安装其自启动项 `krdp-audio-relay-send-gui.desktop`。
  右上角是**设置齿轮**按钮：设置页包含界面语言（上述 8 种，启动按 locale 自动选择）、
  **开机自启（发送端配置）**（写入/隐藏 `~/.config/autostart/krdp-audio-relay-send-gui.desktop`）、
  **开机自启（发送端 daemon，systemd）**（通过 `systemctl --user enable/disable krdp-audio-relayd.service`
  管理 systemd 用户服务）以及“关于”信息（版本号 `v0.2.0 · 发送端配置 GUI`、项目地址、界面框架、
  传输协议、许可证 MIT OR Apache-2.0 和功能说明）。
* 所有可改设置都显示在表单里：采集源、监听地址、监听端口、编码（Combobox：Opus / PCM s16le）、Opus 码率；
  每项旁边有 `?` 悬停 tooltip 说明。
* **启动 / 停止发送端按钮**：daemon 未运行时显示“启动发送端”，点击先保存当前表单再拉起
  `krdp-audio-relayd.service`（systemd 用户服务）；未安装服务文件的开发环境下回退为 `systemd-run --user
  --unit=krdp-audio-relayd` 临时单元。运行中显示“停止发送端”。daemon 未运行时表单从
  `sender.json`/默认值加载，“保存并应用”直接写文件，启动后生效。
* `保存并应用` 在所有设置项下方最右侧，保存整份配置：daemon 运行中优先走 Unix socket `set_config`
  （重写 `sender.json`、端口/bind 立即重绑、采集源/编码对新连接生效）；daemon 未运行则直接写文件。
* 状态区只显示：监听地址 / 接收端连接 / 延迟（接收端上报，来自接收端的 `STATS`）——不显示发送帧数/字节数。
* 与接收端 GUI 完全解耦：两者都在时是三个独立进程（daemon + send-gui + recv-gui），
  Linux 本地回环测试应同时启动这三个（或无头 CLI 替换 recv-gui）。

**图标**：主题来自 KRdp 桌面入口使用的 `krfb` 图标（显示器 + 深色边框 + 蓝色屏幕）；我们的不同之处是
屏幕内改为白色音频波形，仅屏幕底色和右上角圆形角标区分角色：发送端蓝色屏幕 + 深蓝小喇叭角标
（带 3 道声波），接收端青绿色屏幕 + 深青小耳机角标。
图标同时用于窗口标题栏（借助 `.desktop` + hicolor 图标主题）、Linux 启动项、NSH 打包图标；Windows 普通
`cargo build` 通过 `ui-recv/build.rs` + `winresource` 嵌入 `assets/icon.ico`。

## Windows 使用

Windows 端（`cpal` WASAPI 输出 + NSH Win32 托盘/窗口）已完成首次构建与人工验证（2026-12-20）：
构建脚本/手动 cargo 构建、连接 Linux 发送端并播放、托盘与关闭隐藏、配置保存
（`%APPDATA%\krdp-audio-relay\receiver.json`）、语言切换与 `winresource` 图标嵌入均验证通过。
每次 GitHub Release 同时提供两种 Windows 包：便携版
`krdp-audio-relay_<version>_windows-x64.zip`（接收端 GUI + CLI）和 Inno Setup 安装包
`krdp-audio-relay_<version>_windows-x64_setup.exe`（安装向导，脚本见
`contrib/windows/installer.iss`，默认装到当前用户目录并创建开始菜单入口，可选桌面快捷方式）。
步骤（任一方式）：

**方式 A：构建脚本（推荐）**

1. 安装 Rust（MSVC 工具链，edition 2024 需要 Rust ≥ 1.85）、Visual Studio Build Tools（C++ 工作负载）；
   `opusic-sys` 的 bundled 构建还需要 CMake（VS 通常自带，否则 `winget install Kitware.CMake`）。
2. 把整个仓库拷到 Windows，在仓库根目录运行：

   ```powershell
   contrib\build-windows.bat
   ```

   脚本会定位 Windows SDK 的 `rc.exe`（写入 `RC_PATH`），构建 release workspace 和接收端 GUI。

**方式 B：手动 cargo（不需要 NSH CLI）**

1. 同上准备好 MSVC 工具链、Build Tools 与 CMake。
2. 在仓库根目录：

   ```powershell
   cargo build --release --manifest-path ui-recv\Cargo.toml
   ```

3. 运行 `ui-recv\target\release\krdp-audio-relay-recv-gui.exe`。窗口出现后填 Linux 机器的局域网 IP（如 `192.168.1.100`）
   和端口 `47800`，点“连接”。Windows 首次运行若弹出防火墙提示，因为接收端是**主动外连**，可直接允许或取消，
   不影响使用。关闭窗口会隐藏到系统托盘；从托盘菜单“退出”。

**方式 C：NSH 打包**

```powershell
nsh package ui-recv --target windows
```

生成 `.nsh\out\KRdp Audio Relay Receiver\KRdp Audio Relay Receiver.exe` 及 zip/安装脚本（需要 NSH CLI 与
本机 Rust/VS 环境）。
由于 `ui-recv` crate 通过相对路径依赖 `../crates/krdp-audio-relay-core`，打包时请保持仓库目录结构。
Windows 端只运行接收端 GUI；发送 daemon 和发送端配置 GUI 都只在 Linux 上运行。

说明：`cpal` 输出按 48 kHz 立体声 f32 打开系统默认输出设备（如设备/驱动不支持该格式，`last_error`
会显示错误）。其他 Windows 版本或特殊声卡驱动未逐一覆盖。Linux 上的 NSH 窗口/托盘/图标/语言切换也已实测工作。

## 自动化测试与性能（2026-12-20，Linux）

* `cargo test --workspace` 全绿：core 单元测试 12 passed（1 ignored），`tests/ab_compare.rs` 1 passed（1 ignored）。
  覆盖 ±200/±1000 ppm 时钟漂移、2 帧突发到达、零漂移、欠载后重新缓冲、`目标 + 150 ms` 延迟上限、
  滑步交叉淡化以及左右声道一致性（`slips_keep_left_and_right_channels_aligned`）。
* A/B 仿真（旧版固定缓冲 vs 新版自适应缓冲，600 s、目标 40 ms）：±200/±1000 ppm 漂移下旧版出现
  7–56 次欠载/丢帧，新版为 0；100 ms 网络卡顿后旧版还会持续出现 4–5 次欠载，新版在卡顿当下 1 次欠载后
  重新缓冲恢复，之后 0 次。`live_link_old_vs_new`（默认 ignored）可在真实链路上复测。
* 渲染吞吐（默认 ignored 的 benchmark）：40000 帧 × 10 ms 音频，debug 2.073 s（193× 实时），
  release 0.069 s（5768× 实时），一路 48 kHz 立体声约占 0.017% 单核 CPU。跑法：
  `cargo test -p krdp-audio-relay-core --release --lib render_throughput -- --ignored --nocapture`。

## 本机回环测试结果（2026-12-19，Linux）

环境：PipeWire + pipewire-pulse，无硬件输出（KDE 会话只有 `auto_null`，另用 `pactl load-module
module-null-sink` 建了 `krdp_audio_relay` / `krdp_audio_relay_out` 两个测试 sink）。链路：
`paplay --device=krdp_audio_relay tone.wav` → `krdp-audio-relayd`（抓 `krdp_audio_relay.monitor`，Opus）→ TCP 127.0.0.1:47800
→ `krdp-audio-relay-recv --output krdp_audio_relay_out` → 抓 `krdp_audio_relay_out.monitor` / 同时用 `--wav` 记录。

* 440 Hz、3.00 s 测试音：`recv.wav` 检出 440.0 Hz、3.01 s；`krdp_audio_relay_out.monitor` 录回同样 440.0 Hz、3.01 s。
* 连续发送 100 帧/秒；接收端 `recv/decoded/played` 一致（测试 8 s：800/800/798），除启动时 1 次预填充
  欠载外无丢帧、无欠载；接收端队列 0–20 ms，Pulse 设备延迟约 10–17 ms，`est_playout_latency` ≈ 13–34 ms
   （不含发送端采集的 10 ms 分片延迟），总延迟在几十毫秒量级，远低于浏览器 HTTP 流的几十秒。
* 通过 `krdp-audio-relayd` 的 Unix socket 执行 `{"cmd":"status"}` / `{"cmd":"set_config",...}` 验证配置 GUI 控制通道可用，
  daemon 会持久化 `sender.json` 并重建监听。
* NSH GUI（已拆分为两个独立 app）：`ui-recv` 与 `ui-send` 在 Linux 下都通过 `cargo build`；用 transient
  systemd 用户单元实测三个进程（`krdp-audio-relayd` + `krdp-audio-relay-send-gui` + `krdp-audio-relay-recv-gui`）
  可同时运行，接收端 GUI 的 GTK 窗口与进程稳定，托盘通过 StatusNotifierItem 注册到 Plasma
  （`org.kde.StatusNotifierItem-<pid>-1/StatusNotifierItem`），日志无警告。
* GUI 迭代（2026-12-19 晚，截图核对）：发送端窗口标题栏显示 KRdp 显示器主题图标（蓝色屏幕 + 3 波纹喇叭角标），
  接收端为青绿色屏幕 + 耳机角标；窗口标题与正文大标题一致（`KRdp Audio Relay · 发送端/接收端`）；中/英文切换
  会更新窗口标题与界面文字（`ui.json` 持久化）；发送端“停止发送端”/“保存并应用”位置正确，长状态不再折行重叠；
  接收端去掉输出设备输入，显示预缓冲字段与延迟。延迟回传实测：CLI 接收端报告 `est_playout_latency≈22 ms`
  时，daemon 的 `status` 中 `peer_total_ms=18, peer_queue_ms=0, peer_device_ms=18`。
  GUI 按钮点击（启动/停止、连接）、tooltip 悬停与 Windows 端行为未自动化验证。

## 安全边界

* 明文 TCP，无认证、无加密。请只在可信局域网使用，不要把 47800 端口映射到公网。
* 跨公网需求请套 WireGuard / Tailscale / SSH 隧道；或者以后在 TCP 上加 TLS 1.3 + 预共享密钥/证书。
  当前协议版本与帧头已预留版本字段，可做协议升级。

## 已知问题 / 后续

* 公网直连（TLS、认证、NAT 穿透）未做。
* Windows 端构建与基本使用已实测（见上）；其他 Windows 版本/声卡驱动未逐一覆盖。
* 接收端 GUI 固定播放到系统默认输出设备；多输出设备选择只在无头 CLI 的 `--output` 中保留。
* 发送端 GUI 的启动/停止按钮依赖 systemd 用户会话；无 systemd 的环境只能手动启动 `krdp-audio-relayd`。
* 发送端在这台机器上如遇 KDE 显示“没有音频设备”，那是 SDDM greeter 占据 seat、`/dev/snd` ACL 只给
  `sddm` 导致（把用户加入 `audio` 组并重新登录可恢复硬件声卡访问）；与本工具的虚拟 sink 捕获无关。
* `audio_http.py` 是早期浏览器版本（延迟大、需浏览器），保留仅作应急。

## 许可证

本项目以 **MIT OR Apache-2.0** 双许可发布，任选其一；完整文本见仓库根目录的
`LICENSE-MIT` 与 `LICENSE-APACHE`。

## 开发与分支模型

- `develop`：日常开发分支，所有功能、修复、文档改动先提交到这里，并保持可构建、可测试。
- `main`：发布分支，不直接做功能开发；只通过合并 `develop` 更新，并在 `main` 上打版本 tag 发版。
- 发版流程：在 `develop` 验证通过 → 合并到 `main` → 在 `main` 上打 `vX.Y.Z` tag → 推送 `main` 与 tag（同时把 `main` 合回 `develop` 保持同步）。
