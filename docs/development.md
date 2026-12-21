# KRdp Audio Relay 开发与架构文档

> 中文 | [English](development.en.md) · 用户使用说明见 [user-guide.md](user-guide.md)

## 1. 架构与进程模型

发送端拆成三个独立进程，接收端独立运行：

| 进程 | 平台 | 职责 |
|---|---|---|
| `krdp-audio-relayd` | Linux | 无头发送 daemon：采集 monitor → 编码 → TCP 监听/发送；Unix socket JSON IPC |
| `krdp-audio-relay-send-gui` | Linux | 发送端配置 GUI：通过 IPC 读写配置、启动/停止 daemon；托盘常驻 |
| `krdp-audio-relay-recv-gui` | Windows / Linux | 接收端 GUI：连接/断开、缓冲配置、托盘常驻、延迟显示 |
| `krdp-audio-relay-recv` | Windows / Linux | 无头接收端 CLI，用于脚本/回归/录 WAV |

代码位置：

```
crates/krdp-audio-relay-core/   协议、Opus/PCM 编解码、配置、i18n、autostart、IPC、发送/接收引擎、脉冲后端
crates/krdp-audio-relay-cli/    daemon 与无头接收 CLI 二进制
ui-send/                        NSH 发送端配置 GUI（独立 workspace，路径依赖 core）
ui-recv/                        NSH 接收端 GUI（独立 workspace，路径依赖 core）
contrib/                        Linux 安装脚本、.deb 打包、Windows 构建脚本与 Inno Setup 脚本、桌面/图标资源
.github/workflows/ci.yml        GitHub Actions CI
```

## 2. 协议（v1，little-endian）

TCP 帧头 22 字节：`magic "KRDA" (4) | version=1 (u16) | kind (u8) | codec (u8) | seq (u32) |
timestamp (u64, 48 kHz 采样计数) | payload_len (u16, 22) | payload`。

* `kind`: 1=HELLO, 2=AUDIO, 3=BYE, 4=STATS
* `codec`: 1=Opus（10 ms 包），2=PCM s16le（1920 B = 480 帧 × 2 声道）
* `HELLO` payload（10 B）：`channels u8, frame_ms u8, sample_rate u32, bitrate u32`
* `STATS` payload（12 B，接收端→发送端）：`total_ms u32, queue_ms u32, device_ms u32`，每秒一帧
* 发送端监听 TCP（默认 `0.0.0.0:47800`），接收端主动连接；断线后接收端自动重连，单接收端连接。

## 3. 自适应播放缓冲与漂移补偿（`receiver.rs`）

* 目标缓冲 `buffer_ms`（默认 40 ms，10–500 ms）；播放开始与欠载后重新缓冲都必须达到目标。
* 漂移控制器：对缓冲液面（每声道帧数）做时间常数 1 s 的低通滤波，累计误差积分（`DRIFT_GAIN=0.5`），
  当积分达到 1 触发一次滑步（slip）。±1000 ppm 漂移长期不累积。
* 滑步以**整立体声帧**为单位（`FRAME_CH=2` 个 interleaved 样本），在 1 ms 内逐声道线性交叉淡化：
  缓冲偏高时丢一帧（Drop），偏低时重复一帧（Dup）。最小间隔 3 ms（最大纠偏约 6900 ppm）。
  注意：滑步必须移动偶数个 interleaved 样本，否则左右声道奇偶会反转。
* 欠载：在当前输出尾部 64 样本淡出到静音，标记未启动并等待重新缓冲；恢复时淡入。
* 延迟上限：超过 `target + 150 ms` 时一次性丢最旧整帧回落到目标。
* 接收引擎同时统计 `slips`、`peak_queued_ms`、`max_arrival_gap_ms`、`late_frames`（CLI 打印）。

## 4. 构建

```bash
cargo build --release --workspace                                # core + CLI
cargo build --release --manifest-path ui-recv/Cargo.toml         # 接收端 GUI（需要 gtk4 开发包）
cargo build --release --manifest-path ui-send/Cargo.toml         # 发送端配置 GUI
```

依赖：Rust（edition 2024 需 ≥ 1.85）、`libpulse` 开发文件、`opus`（`opusic-sys` 默认用 CMake
构建 bundled libopus）、`gtk4`（NSH Linux 后端）。Windows 需要 MSVC 工具链、VS Build Tools C++ 与 CMake，
可用 `contrib/build-windows.bat`（自动定位 Windows SDK `rc.exe` 并设置 `RC_PATH`）。

## 5. 测试与性能

```bash
cargo test --workspace
# A/B 对照（旧版固定缓冲 vs 新版自适应缓冲）：
cargo test -p krdp-audio-relay-core --release --test ab_compare -- --nocapture
# 渲染吞吐 benchmark（默认 ignored）：
cargo test -p krdp-audio-relay-core --release --lib render_throughput -- --ignored --nocapture
```

* 单元测试：漂移 ±200/±1000 ppm、突发到达、零漂移、欠载重缓冲、150 ms 上限、滑步交叉淡化、
  左右声道一致性、Linux autostart 文件读写等。
* A/B 仿真（600 s）：±200/±1000 ppm 下旧版 7–56 次欠载/丢帧，新版 0；100 ms 卡顿后旧版仍有 4–5 次
  欠载，新版卡顿后 0 次。
* 性能：reflease 渲染 40000 帧 × 10 ms 约 0.069 s（5768× 实时，约 0.017% 单核），debug 193×。

## 6. 打包

* **Linux .deb**：`contrib/build-deb.sh` 构建 release 二进制并组装 `/usr/bin`、systemd 用户单元、
  PipeWire drop-in、桌面/自启动入口、图标、文档与许可证；有 `dpkg-deb` 时用它打包，否则 `tar + python3`
  生成 ar 归档。支持 `--skip-build` 与 `DEB_ARCH=`。
* **Arch Linux**：`contrib/arch/PKGBUILD` 将 Release 的 `.deb` 重新打包为 `krdp-audio-relay-bin`
  （x86_64，`-bin` 表示二进制重打包），依赖改为 Arch 包名、许可证装到
  `/usr/share/licenses/krdp-audio-relay-bin/`、`backup` 标记配置文件，
  `krdp-audio-relay-bin.install` 在安装时 `systemctl --global enable krdp-audio-relayd.service`、卸载前
  disable；release 二进制已 strip，因此设置 `!strip !debug`。用 `makepkg -si` 安装、
  `sudo pacman -R krdp-audio-relay-bin` 卸载。
* **Windows**：`contrib/build-windows.bat` 构建 workspace 与接收端 GUI；发行同时提供便携 zip 和
  `contrib/windows/installer.iss`（Inno Setup）安装包。
* 两个 GUI 的安装与 autostart 路径：Linux `~/.config/autostart/*.desktop`（禁用写 `Hidden=true`）；
  Windows `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`；daemon 自启通过
  `systemctl --user enable/disable krdp-audio-relayd.service`。

## 7. CI 与发版

GitHub Actions（`.github/workflows/ci.yml`）：

* Linux job：`cargo test --workspace` → release 构建 workspace 与两个 GUI → `build-deb.sh --skip-build`
  → 安装 `.deb` 冒烟测试（CLI `--help`、服务/配置存在）→ 上传 `.deb`。
* Windows job：`contrib\build-windows.bat` → 生成便携 zip 与安装 zip/安装包 → 上传。
* Release job（仅 `v*` tag）：下载产物，从 `CHANGELOG.md` 提取对应版本小节（中文在前、English 在后），
  重建 GitHub Release 并上传 `.deb` 与 Windows 资产。
* 注意：新 GitHub 仓库为 SHA-256 对象格式，workflow 使用 `actions/checkout@v7` 以支持。

发版流程：`develop` 验证通过 → 更新 `CHANGELOG.md` → 合并 `main` → 在 `main` 打 `vX.Y.Z` tag →
推送 `main` 与 tag → 把 `main` 合回 `develop`。约定见根目录 `AGENTS.md`。

## 8. 许可证

MIT OR Apache-2.0（见 `LICENSE-MIT`、`LICENSE-APACHE`）。
