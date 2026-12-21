# KRdp Audio Relay User Guide

> [中文](user-guide.md) | English · Project overview: [README.en.md](README.en.md)

KRdp (KDE's RDP server) does not support RDP audio redirection yet, so a KDE Plasma session accessed
through KRdp has no remote sound. KRdp Audio Relay provides an independent LAN audio channel: a Linux
sender captures a virtual output device (or any monitor source), encodes the audio and streams it over
TCP to a receiver (Windows / Linux) that plays it.

## 1. Requirements

| Role | System | Notes |
|---|---|---|
| Sender | Linux with PipeWire / PulseAudio | `krdp-audio-relayd` + sender config GUI; a systemd user service is recommended |
| Receiver | Windows 10/11 or Linux | Receiver GUI (tray) or headless CLI; Linux playback needs PulseAudio/PipeWire |

Trusted LAN / VPN only: transport is plaintext TCP without authentication or encryption; do not expose
port 47800 to the public internet.

## 2. Installation

### Linux (current user, no root required)

```bash
./contrib/install-linux.sh
```

Builds and installs the four binaries into `~/.local/bin`, installs the virtual sink config, the systemd
user service, desktop entries, autostart entries and icons, and enables `krdp-audio-relayd.service`.

### Linux (Debian / Ubuntu, system-wide .deb)

```bash
./contrib/build-deb.sh
sudo apt install ./dist/krdp-audio-relay_0.2.0_amd64.deb   # or: sudo dpkg -i ...
```

Installs `/usr/bin/` binaries, `/usr/lib/systemd/user/krdp-audio-relayd.service`,
`/etc/pipewire/pipewire.conf.d/50-krdp-audio-relay.conf`, desktop entries, `/etc/xdg/autostart/` entries,
icons and docs. Remove with `sudo apt remove krdp-audio-relay`.

### Linux (Arch, system-wide PKGBUILD install)

```bash
cd contrib/arch
makepkg -si
```

The PKGBUILD reuses the GitHub release `.deb` and repackages it as `krdp-audio-relay-bin` (x86_64; `-bin`
marks a repackage of prebuilt binaries), with files and removal tracked by pacman
(`sudo pacman -R krdp-audio-relay-bin`); it enables
`krdp-audio-relayd.service` globally via `systemctl --global enable`. In the current session run
`systemctl --user daemon-reload && systemctl --user enable --now krdp-audio-relayd.service`, then restart
PipeWire or log in again. If you previously used `install-linux.sh`, first delete
`~/.local/bin/krdp-audio-relay*`, `~/.config/systemd/user/krdp-audio-relayd.service`,
`~/.config/pipewire/pipewire.conf.d/50-krdp-audio-relay.conf`,
`~/.config/autostart/krdp-audio-relay-*.desktop` and
`~/.local/share/applications/org.aeroscis.krdpaudio.*` (plus the matching icons). If GitHub is
unreachable, put the release `.deb` in `contrib/arch/` (sha256 is still verified).

### Windows (receiver only)

Every GitHub Release ships two packages:

* Portable `krdp-audio-relay_<version>_windows-x64.zip`: extract and run `krdp-audio-relay-recv-gui.exe`
* Installer `krdp-audio-relay_<version>_windows-x64_setup.exe` (Inno Setup): per-user install, Start Menu
  entry and optional desktop shortcut

Or build from source (Rust ≥ 1.85, MSVC toolchain + VS Build Tools C++ workload + CMake):

```powershell
contrib\build-windows.bat
```

## 3. First-time setup (Linux sender)

1. Ensure the virtual sink `krdp_audio_relay` ("KRdp Audio Relay (Remote)") exists. The installer / `.deb`
   / Arch package ships a PipeWire drop-in; restart PipeWire or log in again. To load it temporarily:
   ```bash
   pactl load-module module-null-sink sink_name=krdp_audio_relay \
     sink_properties="device.description=KRdp_Audio_Relay_(Remote)"
   ```
2. Start the sender daemon (the installer / `.deb` / Arch package enables the systemd user service):
   ```bash
   systemctl --user enable --now krdp-audio-relayd.service
   # or run directly: ./target/release/krdp-audio-relayd
   ```
3. In the Plasma volume mixer (or `pavucontrol`), route the audio you want to forward to
   "KRdp Audio Relay (Remote)". The virtual sink does not change the default output; nothing is routed
   automatically.
4. Open `krdp-audio-relay-send-gui` and check capture source (default `krdp_audio_relay.monitor`), listen
   address (default `0.0.0.0`), port (default `47800`), codec (Opus / PCM) and bitrate.

## 4. Connecting a receiver

### Receiver GUI (Windows / Linux)

1. Start `krdp-audio-relay-recv-gui` (tray-resident; closing the window hides it to the tray).
2. Enter the Linux sender's LAN IP (e.g. `192.168.1.100`), port `47800` and pre-buffer (10–500 ms, default 40).
3. Click Connect; config is saved to `~/.config/krdp-audio-relay/receiver.json` (Windows:
   `%APPDATA%\krdp-audio-relay\receiver.json`). Connection state and latency (playout buffer + output device)
   refresh every second.
4. Audio plays on the system default output device; use the headless CLI `--output` to pick another device.

### Headless receiver CLI (tests / scripts)

```bash
krdp-audio-relay-recv --host 192.168.1.100 --port 47800 --buffer-ms 40
# optional: --output SINK --duration SECONDS --wav FILE --stats-interval 1
```

## 5. UI and Settings page

Both GUIs have a **gear button** at the top right. The Settings page contains:

* **UI language**: 中文, English, 日本語, Deutsch, Français, Italiano, Español, 한국어. The startup language
  is auto-detected from the system locale; an explicit choice is saved to `ui.json` and updates the window
  title, UI and tray menu immediately.
* **About**: version, project URL, UI framework (NSH 0.9), transport protocol, license (MIT OR Apache-2.0)
  and description.
* **Launch at login**:
  * Receiver GUI: on Linux writes/hides `~/.config/autostart/krdp-audio-relay-recv-gui.desktop`
    (`Hidden=true` overrides a system-wide autostart entry); on Windows writes/deletes the
    `KrdpAudioRelayReceiver` value under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
  * Sender config GUI: writes/hides `~/.config/autostart/krdp-audio-relay-send-gui.desktop`.
  * Sender daemon: `systemctl --user enable/disable krdp-audio-relayd.service` (systemd user service). In a
    development setup without the unit installed, install it first (`contrib/install-linux.sh`, `.deb` or
    the Arch package).

Use Back / Close to return to the main page. Every setting has a `?` hover tooltip.

### Sender config GUI

* **Start / stop sender**: shows "Stop sender" while running, otherwise "Start sender" (saves the form and
  starts the systemd user service; falls back to a transient `systemd-run --user` unit when no unit file
  exists).
* Settings: capture source (monitor), listen address, listen port, codec (Opus / PCM s16le), Opus bitrate
  (6000–510000 bps).
* **Save & apply**: with the daemon running uses Unix-socket `set_config` (rebinds port/address
  immediately); otherwise writes `sender.json` and applies on next start.
* Status rows: listen address, receiver connection, receiver-reported latency; no frame/byte counters.

### Receiver GUI

* Sender address, port, pre-buffer; Connect / Disconnect buttons.
* Status: connection state and codec, latency; error messages.

## 6. Config files and environment variables

| File / variable | Location / purpose |
|---|---|
| `sender.json` | `~/.config/krdp-audio-relay/sender.json`: sender config |
| `receiver.json` | Receiver config (Linux `~/.config/krdp-audio-relay/`, Windows `%APPDATA%\krdp-audio-relay\`) |
| `ui.json` | UI language preference for both GUIs (`language`, `language_explicit`) |
| `KRDP_AUDIO_RELAY_CONFIG_DIR` | Override config directory |
| `KRDP_AUDIO_RELAY_SOCKET` | Override daemon control Unix socket (default `$XDG_RUNTIME_DIR/krdp-audio-relayd.sock`) |
| `KRDP_AUDIO_RELAY_DAEMON` | Override daemon binary lookup in sender GUI |

Command-line options:

* `krdp-audio-relayd --config PATH --socket PATH --bind ADDR --port PORT --source SOURCE --codec opus|pcm --bitrate BPS`
* `krdp-audio-relay-recv --host HOST --port PORT --output SINK --buffer-ms 40 --duration SECONDS --wav FILE --stats-interval 1`

## 7. Troubleshooting

* **Virtual sink missing**: ensure `50-krdp-audio-relay.conf` is in `/etc/pipewire/pipewire.conf.d/` or
  `~/.config/pipewire/pipewire.conf.d/`, then `systemctl --user restart pipewire pipewire-pulse` or log in again.
* **No remote sound**: confirm apps are routed to "KRdp Audio Relay (Remote)", the daemon is listening and
  the receiver is connected; check the capture source (`krdp_audio_relay.monitor`).
* **Windows cannot connect**: allow TCP 47800 on the Linux firewall; the receiver is outbound, so a Windows
  firewall prompt can be allowed or dismissed.
* **Windows no output / error**: `cpal` opens the default output device for 48 kHz stereo f32; unsupported
  devices/drivers show the error in the error row.
* **High latency / stutter**: increase the receiver pre-buffer (e.g. 60–100 ms) on jittery Wi-Fi; the receiver
  compensates clock drift (±1000 ppm) with whole-frame crossfaded slips.
* **Sender GUI fails to start**: ensure `krdp-audio-relayd.service` is installed and you are in a systemd
  user session (`systemctl --user status krdp-audio-relayd.service`).
* **KDE says "no audio device"**: SDDM's greeter may hold the seat and `/dev/snd` ACL only grants `sddm`;
  add your user to the `audio` group and log in again. This is unrelated to virtual sink capture.
* **Reconnects**: the receiver reconnects automatically; the sender serves one receiver at a time.

## 8. Security and license

* Plaintext TCP, no authentication/encryption; trusted LAN/VPN only. Tunnel through WireGuard / Tailscale /
  SSH for WAN use.
* Forwards playback audio only (sink monitor); no microphone capture.
* License: MIT OR Apache-2.0 (see `LICENSE-MIT` and `LICENSE-APACHE`).
