# Changelog

All notable changes to KRdp Audio Relay are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### 中文

#### 新增

- Arch Linux 打包：新增 `contrib/arch/PKGBUILD` 与 `krdp-audio-relay-bin.install`，将 GitHub Release 的
  `.deb` 重新打包为 pacman 管理的 `krdp-audio-relay-bin` 包（`-bin` 表示二进制重打包；依赖改为 Arch 包名、许可证按 Arch 规范放置、
  自动启用 `krdp-audio-relayd.service`）；README 与用户/开发文档补充 Arch 安装及从 `install-linux.sh`
  用户级安装迁移的说明。

### English

#### Added

- Arch Linux packaging: add `contrib/arch/PKGBUILD` and `krdp-audio-relay-bin.install`, repackaging the GitHub
  Release `.deb` into a pacman-managed `krdp-audio-relay-bin` package (`-bin` marks prebuilt binaries; Arch dependency names, licenses in the
  Arch location, daemon service enabled automatically); document Arch installation and migration from the
  per-user `install-linux.sh` setup in the README and the user/development guides.

## [0.2.0] - 2026-12-20

### 中文

#### 新增

- 两个 GUI 右上角改为**设置齿轮**，原“关于”按钮和语言下拉框移入设置页；设置页包含界面语言（8 种）、开机自启开关和关于信息（版本、项目地址、界面框架、协议、许可证、功能说明）。
- **开机自启（接收端 GUI）**：Linux 管理 `~/.config/autostart/krdp-audio-relay-recv-gui.desktop`（`Hidden=true` 可覆盖系统级自启动项）；Windows 管理 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 下的 `KrdpAudioRelayReceiver`。
- **开机自启（发送端）**：发送端配置 GUI 支持配置 GUI 自身的开机自启，以及通过 `systemctl --user enable/disable krdp-audio-relayd.service` 管理发送端 daemon 的 systemd 用户服务自启。
- 补充完整文档：`docs/user-guide.md` / `docs/user-guide.en.md`（安装、使用、设置页、配置项、CLI、故障排查）与 `docs/development.md` / `docs/development.en.md`（架构、协议、缓冲算法、测试/性能、打包、CI、发版），README 增加文档入口。

#### 修复

- 设置齿轮图标在按钮内垂直/水平居中。
- 帮助问号徽章改用内嵌 PNG 图像绘制，避免 NSH 顶部裁剪问号字形；主界面底部说明文字移除字面 `?` 并缩短文案、避免不自然换行。
- 设置页移除重复的底部“关闭”按钮，只保留右上角“返回”。

### English

#### Added

- Both GUIs now use a **gear button** in the top-right corner opening a Settings page that holds the UI language selector (8 languages), the start-at-login toggles and the About information (replacing the separate About button and header language dropdown).
- **Launch receiver at login**: manages `~/.config/autostart/krdp-audio-relay-recv-gui.desktop` on Linux (`Hidden=true` overrides a system-wide autostart entry) and the `KrdpAudioRelayReceiver` value under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` on Windows.
- **Launch sender at login**: the sender config GUI can toggle its own autostart and manage the sender daemon's systemd user service autostart via `systemctl --user enable/disable krdp-audio-relayd.service`.
- Full documentation: `docs/user-guide.md` / `docs/user-guide.en.md` (installation, usage, settings page, configuration, CLI, troubleshooting) and `docs/development.md` / `docs/development.en.md` (architecture, protocol, playout algorithm, tests/benchmarks, packaging, CI, release flow), linked from the READMEs.

#### Fixed

- Center the settings gear icon vertically and horizontally inside its button.
- Draw the help `?` badge as an embedded PNG image so NSH no longer clips the top of the glyph; remove the literal `?` from the main-window footer tip, shorten it and avoid awkward line wrapping.
- Remove the redundant bottom Close button from the settings page, keeping only the top-right Back button.

## [0.1.0] - 2026-12-20

### 中文

首个公开版本。KRdp（KDE 的 RDP 服务端）尚不支持 RDP 音频重定向（KDE bug 491295），
通过 KRdp 访问 KDE Plasma 时远端没有声音；本项目提供一个独立于 KRdp / RDP 的局域网音频通道。

#### 新增

- **三进程架构**：无头发送 daemon `krdp-audio-relayd` + 发送端配置 GUI
  `krdp-audio-relay-send-gui`（Linux）+ 接收端 GUI `krdp-audio-relay-recv-gui`（Windows /
  Linux，托盘常驻），另有可替代接收端 GUI 的无头接收端 CLI `krdp-audio-relay-recv`。
- **传输与编码**：TCP（发送端监听 47800，接收端主动连接）；默认 Opus 10 ms / 48 kHz /
  立体声 / CBR 128 kbps，可选 PCM s16le。
- **自适应接收缓冲与时钟漂移补偿**：默认目标缓冲 40 ms（10–500 ms 可调）；低通滤波缓冲液面 +
  整立体声帧 1 ms 交叉淡化滑步补偿时钟漂移（±1000 ppm 可长期无欠载/无丢帧）；欠载后重新缓冲到
  目标并淡入、欠载边缘淡出；仅超过 `目标 + 150 ms` 时丢最旧整帧以限制延迟。
- **两个 NSH 0.9 原生 GUI**：托盘常驻、关闭隐藏到托盘；8 种界面语言（中文 / English / 日本語 /
  Deutsch / Français / Italiano / Español / 한국어，按系统 locale 自动选择并可手动保存）；
  `?` 悬停说明、关于页面、KRdp 显示器主题图标。
- **发送端配置 GUI（Linux）**：采集源、监听地址/端口、编码、Opus 码率可通过 Unix socket JSON IPC
  保存并立即生效；支持启动/停止发送端（systemd 用户服务）。
- **延迟显示**：接收端每秒通过 `STATS` 帧把“播放缓冲 + 输出设备延迟”回传给发送端，两端 GUI 同步显示。
- **PipeWire 虚拟 sink**：常驻虚拟输出 `krdp_audio_relay`（显示名 “KRdp Audio Relay (Remote)”），
  不改默认输出；附 systemd 用户服务、桌面入口、自启动项和图标。
- **Linux 安装与打包**：`contrib/install-linux.sh`（当前用户、无需 root）；`contrib/build-deb.sh`
  构建 Debian/Ubuntu `.deb`（含 `/usr/bin`、systemd 用户服务、PipeWire 配置、桌面入口、图标、文档）。
- **Windows 发布物**：`contrib/build-windows.bat` 构建脚本；发布同时提供便携 zip
  （`krdp-audio-relay_<version>_windows-x64.zip`）和 Inno Setup 安装包
  （`krdp-audio-relay_<version>_windows-x64_setup.exe`，脚本见 `contrib/windows/installer.iss`）。
- **CI**：GitHub Actions 在 Linux 上跑 workspace 测试、两个 GUI 的 release 构建、`.deb` 打包与安装冒烟，
  在 Windows 上跑构建脚本并生成 zip/安装包；推送 `v*` tag 自动创建 GitHub Release 并上传全部产物。

#### 质量与测试

- `cargo test --workspace` 全绿：core 12 项单元测试 + 1 项 A/B 对照测试通过（各 1 项 ignored）。
- 漂移补偿仿真覆盖 ±200/±1000 ppm、突发到达、零漂移、欠载重缓冲、150 ms 延迟上限、滑步交叉淡化、
  左右声道一致性。
- A/B 对照（旧版固定缓冲 vs 新版自适应缓冲，600 s、40 ms）：±200/±1000 ppm 漂移下旧版 7–56 次
  欠载/丢帧 → 新版 0；100 ms 卡顿后旧版仍有 4–5 次欠载 → 新版卡顿后 0 次。
- 渲染吞吐（release）：40000 帧 × 10 ms 音频 0.069 s ≈ 5768× 实时（debug 193×），一路立体声约占
  0.017% 单核 CPU。
- 已在 Linux 完成本机回环与三进程 GUI 实测；Windows 接收端构建、连接播放、托盘、配置保存、语言切换与
  图标嵌入已实测通过。

#### 已知限制

- 明文 TCP，无认证、无加密，仅用于可信局域网 / VPN；跨公网请套 WireGuard / Tailscale / SSH 隧道。
- 只转发播放声音（sink monitor），不采集麦克风；单接收端连接。
- 发送端 daemon 与发送端配置 GUI 仅支持 Linux；发送端 GUI 启停依赖 systemd 用户会话。
- 接收端 GUI 固定播放到系统默认输出设备；其他 Windows 版本或特殊声卡驱动未逐一覆盖。

#### 许可证

以 **MIT OR Apache-2.0** 双许可发布，任选其一；见 `LICENSE-MIT` 与 `LICENSE-APACHE`。

### English

First public release. KRdp (KDE's RDP server) does not support RDP audio redirection yet
(KDE bug 491295), so this project provides an independent LAN audio channel for KDE Plasma
accessed through KRdp.

#### Added

- Three independent processes: headless sender daemon `krdp-audio-relayd`, sender
  configuration GUI `krdp-audio-relay-send-gui` (Linux), and receiver GUI
  `krdp-audio-relay-recv-gui` (Windows/Linux, tray-resident), plus the headless receiver CLI
  `krdp-audio-relay-recv` as an alternative to the receiver GUI.
- TCP transport (sender listens on 47800, receiver connects) with Opus 10 ms / 48 kHz /
  stereo / CBR 128 kbps by default, and optional PCM s16le.
- Adaptive receiver jitter buffer (default target 40 ms, configurable 10–500 ms): low-pass
  filtered buffer-level drift compensation with whole-stereo-frame 1 ms crossfaded slips
  (±1000 ppm with no long-term underruns/drops), re-buffering and fades around underruns,
  and a hard latency cap at target + 150 ms.
- Two NSH 0.9 native GUIs with tray residency, close-to-tray, 8 UI languages (中文, English,
  日本語, Deutsch, Français, Italiano, Español, 한국어) with locale auto-detection, `?` hover
  tooltips, About pages and KRdp monitor-theme icons.
- Sender config GUI controls over Unix-socket JSON IPC (capture source, bind address/port,
  codec, Opus bitrate, Save & apply) and start/stop of the sender via systemd user service.
- Receiver latency feedback (`STATS`) every second, shown in both GUIs.
- Persistent PipeWire virtual sink `krdp_audio_relay` ("KRdp Audio Relay (Remote)") without
  changing the default output, plus systemd user service, desktop/autostart entries and icons.
- Linux installers: per-user `contrib/install-linux.sh` and Debian/Ubuntu packaging via
  `contrib/build-deb.sh` (uses `dpkg-deb` when available, tar+python3 ar fallback otherwise).
- Windows release artifacts: `contrib/build-windows.bat` build script, a portable zip
  (`krdp-audio-relay_<version>_windows-x64.zip`) and an Inno Setup installer
  (`krdp-audio-relay_<version>_windows-x64_setup.exe`, script in `contrib/windows/installer.iss`).
- GitHub Actions CI: Linux workspace tests, release builds of both GUIs, `.deb` packaging and
  install smoke test; Windows build plus zip/installer packaging; pushing a `v*` tag creates,
  updates and uploads all artifacts to the GitHub Release.

#### Quality and tests

- `cargo test --workspace` is green: 12 core unit tests and 1 A/B comparison test passed
  (1 ignored each).
- Drift compensation simulations cover ±200/±1000 ppm, burst arrival, zero drift, underrun
  re-buffering, the 150 ms latency cap, crossfaded slips and stereo channel alignment.
- A/B simulation (old fixed buffer vs new adaptive buffer, 600 s, 40 ms target): at
  ±200/±1000 ppm the old buffer had 7–56 underruns/drops → the new one had 0; after a 100 ms
  stall the old buffer kept underrunning 4–5 times → the new one had 0 after the stall.
- Render throughput (release): 40000 frames × 10 ms in 0.069 s ≈ 5768× real-time (debug
  193×), about 0.017% of one CPU core per 48 kHz stereo stream.
- Verified on Linux (local loopback and three-process GUI) and on Windows (build, playback,
  tray, config persistence, language switch, icon embedding).

#### Known limitations

- Plaintext TCP without authentication or encryption; trusted LAN/VPN only (use
  WireGuard/Tailscale/SSH tunnel for WAN).
- Playback monitor capture only (no microphone); single receiver connection.
- Sender daemon and sender config GUI are Linux-only; the sender GUI start/stop relies on a
  systemd user session.
- The receiver GUI always uses the system default output device; other Windows versions or
  unusual audio drivers have not been verified individually.

#### License

Dual-licensed under MIT OR Apache-2.0; see `LICENSE-MIT` and `LICENSE-APACHE`.
