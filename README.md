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
Cargo.toml                          Rust workspace（core + CLI）
crates/krdp-audio-relay-core/             协议、Opus/PCM 编解码、Pulse/CPAL 后端、发送 daemon、接收引擎、IPC
crates/krdp-audio-relay-cli/              krdp-audio-relayd（发送 daemon）、krdp-audio-relay-recv（无头接收端）
ui-recv/                            NSH 接收端 GUI（Windows / Linux）：托盘 + 接收端控制
ui-send/                            NSH 发送端配置 GUI（Linux）：只通过 IPC 控制 daemon
contrib/pipewire/50-krdp-audio-relay.conf PipeWire 虚拟 sink 配置
contrib/systemd/krdp-audio-relayd.service systemd 用户服务
contrib/autostart/krdp-audio-relay-recv-gui.desktop Linux 桌面自启动（接收端托盘）
contrib/install-linux.sh            Linux 用户级一键安装脚本
audio_http.py                       旧的浏览器 HTTP 音频流方案（legacy，仅作备用）
```

## 关键设计决定

| 项目 | 选择 |
|---|---|
| 语言 | **Rust**（核心 + NSH UI，全栈一种语言；NSH 是 Rust 原生 UI 框架） |
| 界面 | **NSH 0.9.0 原生界面，两个独立 app**：`krdp-audio-relay-recv-gui`（接收端 + 托盘，Windows/Linux）与 `krdp-audio-relay-send-gui`（发送端配置，仅 Linux） |
| 进程模型 | **三个独立进程**：发送 daemon `krdp-audio-relayd` + 发送配置 GUI `krdp-audio-relay-send-gui` + 接收 GUI `krdp-audio-relay-recv-gui`；无头接收 CLI `krdp-audio-relay-recv` 另算。发送配置 GUI 与接收 GUI 不合并 |
| 传输 | **TCP**，发送端监听、接收端连接（不被 Windows 入站防火墙拦、便于以后套 SSH 隧道/TLS） |
| 编码 | 默认 **Opus** 10 ms、48 kHz 立体声、CBR 128 kbps；`--codec pcm` 可切 PCM s16le（调试/纯 LAN） |
| 缓冲 | 接收端预填充 `buffer_ms`（默认 40 ms），超过 `预填充 + 4 帧` 丢最旧帧；欠载补静音 |
| 发送端结构 | 无头 `krdp-audio-relayd`（systemd 用户服务）+ 独立 `krdp-audio-relay-send-gui` 前端，本地 Unix socket JSON 通信 |
| 虚拟 sink | 通过 PipeWire 配置常驻，不设默认；daemon 默认采集 `krdp_audio_relay.monitor`，可在发送端配置 GUI 改源 |
| 公网 | v1 不支持；需要时走 WireGuard / Tailscale / SSH 隧道，协议头预留升级空间 |

## 协议（v1，little-endian）

TCP 帧头 22 字节：

```
0   4   magic = "KRDA"
4   2   version = 1
6   1   kind: 1=HELLO, 2=AUDIO, 3=BYE
7   1   codec: 1=Opus, 2=PCM s16le
8   4   seq (u32)
12  8   timestamp (u64，48 kHz 采样计数，帧首样本)
20  2   payload_len (u16)
22  n   payload
```

* `HELLO` payload（10 B）：`channels u8, frame_ms u8, sample_rate u32, bitrate u32`
* `AUDIO` payload：Opus 时为一帧 10 ms 数据包；PCM 时为 1920 B（480 帧 × 2 声道 × s16le）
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
`krdp-audio-relayd.service`；安装桌面自启动项 `krdp-audio-relay-recv-gui.desktop`；如果当前 PipeWire 还没有
`krdp_audio_relay` sink，则用 `pactl load-module module-null-sink` 立即加载（下次登录由 PipeWire 配置持久生效）。

### 手动运行（不安装）

```bash
# 1) 当前会话里先有虚拟 sink（或把配置文件装入 pipewire.conf.d 后重启 PipeWire/重新登录）
pactl load-module module-null-sink sink_name=krdp_audio_relay \
  sink_properties="device.description=KRdp_Audio_Relay_(Remote)"

# 2) 进程 1：发送 daemon（默认监听 0.0.0.0:47800，采集 krdp_audio_relay.monitor）
./target/debug/krdp-audio-relayd

# 3) 在 Plasma 音量/混音器里把要转发的声音路由到 “KRdp Audio Relay (Remote)”

# 4) 进程 2：发送端配置 GUI（Linux，独立前台窗口；关闭它不影响 daemon）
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
* 填发送端地址/端口/输出设备（留空=默认输出），点“连接”。成功启动后配置保存到
  `~/.config/krdp-audio-relay/receiver.json`。状态每 300 ms 刷新帧数、队列 ms、设备延迟、丢帧/欠载/错误。
* 不包含任何发送端配置 / daemon 控制功能。

**发送端配置 GUI（`krdp-audio-relay-send-gui`，仅 Linux）**
* 独立前台进程（关闭窗口即退出，不常驻托盘，也不负责 daemon 的启停）。
* 通过 Unix socket 轮询 `krdp-audio-relayd` 状态；可改采集源、端口、切换 Opus/PCM 并“保存并应用”
  （daemon 会重写配置并重新绑定监听，新连接生效；已有连接继续用旧配置到断开）。
* `bind` / `bitrate` 不在 GUI 里，需编辑 `~/.config/krdp-audio-relay/sender.json` 或用
  `krdp-audio-relayd --bind/--bitrate` 命令行参数。
* 与接收端 GUI 完全解耦：两者都在时是三个独立进程（daemon + send-gui + recv-gui），
  Linux 本地回环测试应同时启动这三个（或无头 CLI 替换 recv-gui）。

## Windows 使用

当前仓库在 Linux 上开发并验证；Windows 端代码（`cpal` WASAPI 输出 + NSH Win32 托盘/窗口）已写好但
**还需要在 Windows 机器上首次构建与人工验证**。步骤（任一方式）：

**方式 A：普通 cargo（推荐，不需要 NSH CLI）**

1. 安装 Rust（MSVC 工具链，edition 2024 需要 Rust ≥ 1.85）、Visual Studio Build Tools（C++ 工作负载）；
   `opusic-sys` 的 bundled 构建还需要 CMake（VS 通常自带，否则 `winget install Kitware.CMake`）。
2. 把整个仓库（至少 `ui-recv/` 和 `crates/` 保持相对位置）拷到 Windows。
3. 在仓库根目录：

   ```powershell
   cargo build --release --manifest-path ui-recv\Cargo.toml
   ```

4. 运行 `ui-recv\target\release\krdp-audio-relay-recv-gui.exe`。窗口出现后填 Linux 机器的局域网 IP（如 `192.168.1.100`）
   和端口 `47800`，点“连接”。Windows 首次运行若弹出防火墙提示，因为接收端是**主动外连**，可直接允许或取消，
   不影响使用。关闭窗口会隐藏到系统托盘；从托盘菜单“退出”。

**方式 B：NSH 打包**

```powershell
nsh package ui-recv --target windows
```

生成 `.nsh\out\KRdp Audio Relay Receiver\KRdp Audio Relay Receiver.exe` 及 zip/安装脚本（需要 NSH CLI 与
本机 Rust/VS 环境）。
由于 `ui-recv` crate 通过相对路径依赖 `../crates/krdp-audio-relay-core`，打包时请保持仓库目录结构。
Windows 端只运行接收端 GUI；发送 daemon 和发送端配置 GUI 都只在 Linux 上运行。

Windows 端的已知未验证点：本机没有 Windows 工具链，无法编译/运行验证；`cpal` 输出按 48 kHz 立体声
f32 打开默认输出设备（如设备/驱动不支持该格式，`last_error` 会显示错误）；托盘图标、关闭隐藏、配置保存
（`%APPDATA%\krdp-audio-relay\receiver.json`）需在 Windows 上确认。Linux 上的 NSH 窗口/托盘已实测工作。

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
  （`org.kde.StatusNotifierItem-<pid>-1/StatusNotifierItem`），日志无警告。GUI 按钮点击 / Windows 端行为未自动化验证。

## 安全边界

* 明文 TCP，无认证、无加密。请只在可信局域网使用，不要把 47800 端口映射到公网。
* 跨公网需求请套 WireGuard / Tailscale / SSH 隧道；或者以后在 TCP 上加 TLS 1.3 + 预共享密钥/证书。
  当前协议版本与帧头已预留版本字段，可做协议升级。

## 已知问题 / 后续

* 公网直连（TLS、认证、NAT 穿透）未做。
* Windows 端首次构建/托盘/播放需人工验证（见上）。
* 接收端目前只选一个输出设备（Linux 填 Pulse sink 名；Windows 填 cpal 设备显示名，留空为默认）。
* 发送端在这台机器上如遇 KDE 显示“没有音频设备”，那是 SDDM greeter 占据 seat、`/dev/snd` ACL 只给
  `sddm` 导致（把用户加入 `audio` 组并重新登录可恢复硬件声卡访问）；与本工具的虚拟 sink 捕获无关。
* `audio_http.py` 是早期浏览器版本（延迟大、需浏览器），保留仅作应急。

## 开发与分支模型

- `develop`：日常开发分支，所有功能、修复、文档改动先提交到这里，并保持可构建、可测试。
- `main`：发布分支，不直接做功能开发；只通过合并 `develop` 更新，并在 `main` 上打版本 tag 发版。
- 发版流程：在 `develop` 验证通过 → 合并到 `main` → 在 `main` 上打 `vX.Y.Z` tag → 推送 `main` 与 tag（同时把 `main` 合回 `develop` 保持同步）。
