# KRdp Audio Relay v0.1.0

首个公开版本（2026-12-20）。

KRdp（KDE 的 RDP 服务端）尚不支持 RDP 音频重定向（KDE bug 491295），通过 KRdp 访问 KDE Plasma 时
远端没有声音。本项目提供一个独立于 KRdp / RDP 的局域网音频通道：Linux 端把指定音频输出设备（推荐
常驻虚拟 sink）的声音编码后经 TCP 发给对端，对端（Windows / Linux）用小原生进程低延迟播放。

## 主要功能

- **三进程发送端设计**：无头发送 daemon `krdp-audio-relayd` + 发送端配置 GUI `krdp-audio-relay-send-gui`
  + 接收端 GUI `krdp-audio-relay-recv-gui`；发送配置 GUI 与接收 GUI 完全独立。
- **传输与编码**：TCP（发送端监听 47800，接收端主动连接）；默认 Opus 10 ms / 48 kHz / 立体声 /
  CBR 128 kbps，可选 PCM s16le（调试/纯 LAN）。
- **自适应接收缓冲与时钟漂移补偿**：目标缓冲默认 40 ms（10–500 ms 可调）；低通滤波缓冲液面 +
  整立体声帧 1 ms 交叉淡化滑步，±1000 ppm 时钟漂移下可长期无欠载/无丢帧；欠载后重新缓冲到目标并
  淡入、欠载边缘淡出；仅超过 `目标 + 150 ms` 时丢最旧整帧限制延迟。
- **两个 NSH 原生 GUI**：托盘常驻、关闭隐藏到托盘；8 种界面语言（中文 / English / 日本語 / Deutsch /
  Français / Italiano / Español / 한국어，按系统 locale 自动选择并可手动保存）；KRdp 显示器主题图标
  （发送端蓝色屏幕+喇叭角标，接收端青绿色屏幕+耳机角标）；About 页面显示版本与项目信息。
- **发送端配置 GUI（Linux）**：所有可改项（采集源、监听地址/端口、编码、Opus 码率）带 `?` 说明；
  启动/停止发送端（systemd 用户服务）；“保存并应用”实时通过 Unix socket JSON IPC 生效。
- **延迟显示**：接收端每秒通过 `STATS` 把“播放缓冲 + 输出设备延迟”回传发送端，两端 GUI 同步显示。
- **虚拟 sink**：随仓库提供 PipeWire drop-in（`krdp_audio_relay`，显示名 “KRdp Audio Relay (Remote)”），
  常驻但不改默认输出。
- **Linux 安装与打包**：`contrib/install-linux.sh`（当前用户、无需 root）；`contrib/build-deb.sh` 构建
  Debian/Ubuntu `.deb`（`/usr/bin`、systemd 用户服务、PipeWire 配置、桌面入口与自启动、图标、文档）；
  Windows 提供 `contrib/build-windows.bat` 构建接收端 GUI，并已在 Windows 上实测通过。
- **无头接收端 CLI**：`krdp-audio-relay-recv` 用于脚本/回归测试，支持 `--wav` 记录与统计输出。

## 质量与测试

- `cargo test --workspace` 全绿：core 12 项单元测试 + 1 项 A/B 对照测试通过（各 1 项 ignored）。
- 漂移补偿仿真：±200/±1000 ppm 漂移、突发到达、零漂移、欠载重缓冲、150 ms 延迟上限、滑步交叉淡化、
  左右声道一致性。
- A/B 对照（旧版固定缓冲 vs 新版自适应缓冲，600 s、40 ms）：±200/±1000 ppm 漂移下旧版 7–56 次
  欠载/丢帧 → 新版 0；100 ms 网络卡顿后旧版仍有 4–5 次欠载 → 新版卡顿后 0 次。
- 渲染性能（release）：40000 帧 × 10 ms 音频 0.069 s ≈ 5768× 实时（debug 193×），一路立体声约占
  0.017% 单核 CPU。
- 已在 Linux 完成本机回环与三进程 GUI 实测；Windows 接收端构建、连接播放、托盘、配置保存、语言切换与
  图标嵌入已实测通过。

## 安装

- **Linux（当前用户）**：`./contrib/install-linux.sh`
- **Linux（Debian/Ubuntu 系统级）**：`./contrib/build-deb.sh` 后 `sudo apt install ./dist/krdp-audio-relay_0.1.0_amd64.deb`
- **Windows（接收端 GUI）**：安装 MSVC 工具链、Visual Studio Build Tools（C++）与 CMake 后运行
  `contrib\build-windows.bat`，产物为 `ui-recv\target\release\krdp-audio-relay-recv-gui.exe`
- 详细用法见 [README.md](../README.md) 与 [README.en.md](README.en.md)。

## 已知限制

- 仅用于**可信局域网 / VPN**：明文 TCP，无认证、无加密，不支持公网穿透；跨公网请套 WireGuard /
  Tailscale / SSH 隧道。
- 只转发播放声音（sink monitor），不采集麦克风。
- 单接收端连接；断线后接收端自动重连。
- 发送端 daemon 与发送端配置 GUI 仅支持 Linux（发送端 GUI 的启动/停止按钮依赖 systemd 用户会话）。
- 接收端 GUI 固定播放到系统默认输出设备；多设备选择仅在无头 CLI 的 `--output` 中提供。
- 其他 Windows 版本或特殊声卡驱动未逐一覆盖。

## 许可证

本项目以 **MIT OR Apache-2.0** 双许可发布，任选其一；见 [LICENSE-MIT](../LICENSE-MIT) 与
[LICENSE-APACHE](../LICENSE-APACHE)。

---

## English summary

**KRdp Audio Relay v0.1.0** is the first public release (2026-12-20). It provides a low-latency LAN
audio channel for KDE Plasma accessed via KRdp, which has no RDP audio redirection. The Linux sender
side runs as three processes (headless `krdp-audio-relayd` daemon, sender config GUI, receiver GUI);
the receiver also runs on Windows and Linux and plays the Opus 10 ms / 48 kHz stereo stream through a
small adaptive jitter buffer (default 40 ms) with clock-drift compensation (±1000 ppm), crossfaded
whole-frame slips, underrun re-buffering and fades. Both NSH GUIs are tray-resident with 8 UI
languages, `?` tooltips, About pages and receiver latency feedback to the sender. Linux ships a
per-user `install-linux.sh` and a `.deb` build script (`contrib/build-deb.sh`); Windows ships
`contrib/build-windows.bat` and was verified on a Windows machine. Tests cover drift/burst/stall
scenarios and left/right channel alignment; release render throughput is ~5768× real-time.
Transport is plaintext TCP for trusted LAN/VPN only (use WireGuard/Tailscale/SSH for WAN); playback
monitor only, single receiver, Linux-only sender, Windows receiver uses the default output device.
Dual-licensed MIT OR Apache-2.0.
