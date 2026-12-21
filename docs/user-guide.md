# KRdp Audio Relay 用户指南

> 中文 | [English](user-guide.en.md) · 项目总览见 [README](../README.md)

KRdp（KDE 的 RDP 服务端）目前不支持 RDP 音频重定向，通过 KRdp 远程访问 KDE Plasma 时远端没有声音。
KRdp Audio Relay 提供一个独立的局域网音频通道：Linux 发送端采集虚拟输出设备（或任意 monitor）的
声音，编码后经 TCP 实时发给接收端（Windows / Linux）播放。

## 1. 系统要求

| 角色 | 系统 | 说明 |
|---|---|---|
| 发送端 | Linux + PipeWire / PulseAudio | 需要 `krdp-audio-relayd`、发送端配置 GUI；建议用 systemd 用户服务 |
| 接收端 | Windows 10/11 或 Linux | 接收端 GUI（托盘）或无头 CLI；Linux 播放需要 PulseAudio/PipeWire |

仅用于**可信局域网 / VPN**：传输为明文 TCP，无认证、无加密，不要把 47800 直接暴露到公网。

## 2. 安装

### Linux（当前用户，无需 root）

```bash
./contrib/install-linux.sh
```

脚本会构建并安装四个二进制到 `~/.local/bin`，安装虚拟 sink 配置、systemd 用户服务、桌面入口、
自启动项和图标，并启用 `krdp-audio-relayd.service`。

### Linux（Debian / Ubuntu，.deb 系统级安装）

```bash
./contrib/build-deb.sh
sudo apt install ./dist/krdp-audio-relay_0.2.0_amd64.deb   # 或 sudo dpkg -i ...
```

安装内容：`/usr/bin/` 四个二进制、`/usr/lib/systemd/user/krdp-audio-relayd.service`、
`/etc/pipewire/pipewire.conf.d/50-krdp-audio-relay.conf`、桌面入口、`/etc/xdg/autostart/` 自启动项、
图标和文档。卸载：`sudo apt remove krdp-audio-relay`。

### Linux（Arch，PKGBUILD 系统级安装）

```bash
cd contrib/arch
makepkg -si
```

PKGBUILD 复用 GitHub Release 的 `.deb` 并重新打包为 `krdp-audio-relay-bin`（x86_64，`-bin` 表示二进制
重打包），由 pacman 管理文件与卸载（`sudo pacman -R krdp-audio-relay-bin`）；安装时自动
`systemctl --global enable krdp-audio-relayd.service`。
当前会话执行 `systemctl --user daemon-reload && systemctl --user enable --now krdp-audio-relayd.service`，
然后重启 PipeWire 或重新登录。若之前用过 `install-linux.sh`，先删除 `~/.local/bin/krdp-audio-relay*`、
`~/.config/systemd/user/krdp-audio-relayd.service`、`~/.config/pipewire/pipewire.conf.d/50-krdp-audio-relay.conf`、
`~/.config/autostart/krdp-audio-relay-*.desktop` 与 `~/.local/share/applications/org.aeroscis.krdpaudio.*`
及对应图标。GitHub 下载困难时把 Release `.deb` 放到 `contrib/arch/` 即可离线复用（仍校验 sha256）。

### Windows（仅接收端）

GitHub Releases 每个版本提供两种包：

* 便携版 `krdp-audio-relay_<version>_windows-x64.zip`：解压后运行 `krdp-audio-relay-recv-gui.exe`
* 安装版 `krdp-audio-relay_<version>_windows-x64_setup.exe`：安装向导（Inno Setup），默认装到当前用户目录，
  创建开始菜单入口，可选桌面快捷方式

也可从源码构建（需要 Rust ≥ 1.85、MSVC 工具链 + VS Build Tools C++ 工作负载 + CMake）：

```powershell
contrib\build-windows.bat
```

## 3. 首次配置（Linux 发送端）

1. 确认虚拟 sink `krdp_audio_relay` 存在（显示名 “KRdp Audio Relay (Remote)”）：
   安装脚本 / `.deb` / Arch 包会提供 PipeWire drop-in；重启 PipeWire 或重新登录后生效。
   临时加载：
   ```bash
   pactl load-module module-null-sink sink_name=krdp_audio_relay \
     sink_properties="device.description=KRdp_Audio_Relay_(Remote)"
   ```
2. 启动发送端 daemon（打包 / 安装脚本 / Arch 包会启用 systemd 用户服务）：
   ```bash
   systemctl --user enable --now krdp-audio-relayd.service
   # 或直接运行：./target/release/krdp-audio-relayd
   ```
3. 在 Plasma 音量/混音器（或 `pavucontrol`）里，把要转发的声音路由到 “KRdp Audio Relay (Remote)”。
   虚拟 sink 不会改变系统默认输出；不路由就没有远程声音。
4. 打开发送端配置 GUI `krdp-audio-relay-send-gui`，确认采集源（默认 `krdp_audio_relay.monitor`）、
   监听地址（默认 `0.0.0.0`）、端口（默认 `47800`）、编码（Opus / PCM）与码率。

## 4. 连接接收端

### 接收端 GUI（Windows / Linux）

1. 启动 `krdp-audio-relay-recv-gui`（托盘常驻，关闭窗口只隐藏到托盘）。
2. 填写 Linux 发送端的局域网 IP（如 `192.168.1.100`）、端口 `47800`、预缓冲（10–500 ms，默认 40）。
3. 点“连接”；配置保存到 `~/.config/krdp-audio-relay/receiver.json`（Windows 为
   `%APPDATA%\krdp-audio-relay\receiver.json`）。连接状态与延迟（播放缓冲 + 输出设备）每秒刷新。
4. 接收端固定播放到系统默认输出设备；如需指定设备请用无头 CLI 的 `--output`。

### 无头接收端 CLI（测试 / 脚本）

```bash
krdp-audio-relay-recv --host 192.168.1.100 --port 47800 --buffer-ms 40
# 可选：--output SINK --duration SECONDS --wav FILE --stats-interval 1
```

## 5. 界面与设置页

两个 GUI 的窗口右上角都是**设置齿轮**按钮，设置页包含：

* **界面语言**：中文、English、日本語、Deutsch、Français、Italiano、Español、한국어；启动时按系统
  locale 自动选择，手动选择保存到 `ui.json`，切换后窗口标题、界面与托盘菜单立即更新。
* **关于信息**：软件版本、项目地址、界面框架（NSH 0.9）、传输协议、许可证（MIT OR Apache-2.0）、功能说明。
* **开机自启**：
  * 接收端 GUI：Linux 写入/隐藏 `~/.config/autostart/krdp-audio-relay-recv-gui.desktop`
    （`Hidden=true` 会覆盖系统级自启动项）；Windows 写入/删除
    `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 下的 `KrdpAudioRelayReceiver`。
  * 发送端配置 GUI：写入/隐藏 `~/.config/autostart/krdp-audio-relay-send-gui.desktop`。
  * 发送端 daemon：通过 `systemctl --user enable/disable krdp-audio-relayd.service` 启用/移除 systemd
    用户服务自启；开发环境下若未安装服务文件，需先安装单元（`contrib/install-linux.sh`、`.deb` 或 Arch 包）。

设置页返回主界面用“返回/关闭”按钮，设置项均带 `?` 悬停说明。

### 发送端配置 GUI 主界面

* **启动 / 停止发送端**：运行中显示“停止发送端”，否则显示“启动发送端”（点击先保存表单再启动
  systemd 用户服务；无服务文件时回退到临时 `systemd-run --user` 单元）。
* 可改项：采集源（monitor）、监听地址、监听端口、编码（Opus / PCM s16le）、Opus 码率（6000–510000 bps）。
* **保存并应用**：daemon 运行中走 Unix socket `set_config`（立即重绑端口/监听地址）；未运行则只写
  `sender.json`，下次启动生效。
* 状态区：监听地址、接收端连接状态、接收端上报延迟；不显示帧数/字节数。

### 接收端 GUI 主界面

* 发送端地址、端口、预缓冲；连接 / 断开按钮。
* 状态：接收端连接状态与编码、延迟；错误信息。

## 6. 配置文件与环境变量

| 文件 / 变量 | 位置 / 作用 |
|---|---|
| `sender.json` | `~/.config/krdp-audio-relay/sender.json`：发送端配置 |
| `receiver.json` | 接收端配置（Linux `~/.config/krdp-audio-relay/`，Windows `%APPDATA%\krdp-audio-relay\`） |
| `ui.json` | 两个 GUI 的界面语言偏好（`language`、`language_explicit`） |
| `KRDP_AUDIO_RELAY_CONFIG_DIR` | 覆盖配置目录 |
| `KRDP_AUDIO_RELAY_SOCKET` | 覆盖 daemon 控制 Unix socket 路径（默认 `$XDG_RUNTIME_DIR/krdp-audio-relayd.sock`） |
| `KRDP_AUDIO_RELAY_DAEMON` | 发送端 GUI 查找 daemon 二进制时的覆盖路径 |

命令行参数：

* `krdp-audio-relayd --config PATH --socket PATH --bind ADDR --port PORT --source SOURCE --codec opus|pcm --bitrate BPS`
* `krdp-audio-relay-recv --host HOST --port PORT --output SINK --buffer-ms 40 --duration SECONDS --wav FILE --stats-interval 1`

## 7. 故障排查

* **虚拟 sink 没出现**：确认 `50-krdp-audio-relay.conf` 已放入 `/etc/pipewire/pipewire.conf.d/` 或
  `~/.config/pipewire/pipewire.conf.d/`，然后 `systemctl --user restart pipewire pipewire-pulse` 或重新登录。
* **远端没声音**：确认应用已路由到 “KRdp Audio Relay (Remote)”，daemon 正在监听且接收端已连接；
  检查发送端采集源是否为 `krdp_audio_relay.monitor`。
* **Windows 连不上**：确认 Linux 防火墙允许 47800/tcp；接收端是主动外连，Windows 防火墙弹窗可直接允许或取消。
* **Windows 无输出 / 报错**：`cpal` 按 48 kHz 立体声 f32 打开默认输出设备；不支持的设备/驱动会在错误行提示。
* **延迟高 / 断续**：Wi-Fi 抖动大时可把接收端预缓冲调大（例如 60–100 ms）；新版接收端带时钟漂移补偿，
  长期 ±1000 ppm 漂移不会累积成周期卡顿。
* **发送端 GUI 启动失败**：确认 `krdp-audio-relayd.service` 已安装，且当前是 systemd 用户会话
  （`systemctl --user status krdp-audio-relayd.service`）。
* **KDE 显示“没有音频设备”**：可能是 SDDM greeter 占用 seat、`/dev/snd` ACL 只给 `sddm`；把用户加入
  `audio` 组并重新登录可恢复硬件声卡访问，与本工具的虚拟 sink 捕获无关。
* **重连**：接收端断线会自动重连；发送端同一时间只服务一个接收端连接。

## 8. 安全与许可

* 明文 TCP、无认证/加密，仅用于可信局域网或 VPN；跨公网请套 WireGuard / Tailscale / SSH 隧道。
* 只转发播放声音（sink monitor），不采集麦克风。
* 许可证：MIT OR Apache-2.0（见根目录 `LICENSE-MIT`、`LICENSE-APACHE`）。
