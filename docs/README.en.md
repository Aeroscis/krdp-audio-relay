[中文](../README.md) | **English**

# KRdp Audio Relay (`krdp-audio-relay`) — Low-latency LAN remote audio

Repository: <https://github.com/aeroscis/krdp-audio-relay> (product / UI display name: KRdp Audio Relay;
internal identifiers such as binaries, crates, config directory, socket, virtual sink and environment
variables are also unified as `krdp-audio-relay*` / `krdp_audio_relay*`; the two GUIs use App IDs
`org.aeroscis.krdpaudio.sender` and `org.aeroscis.krdpaudio.receiver` respectively).

KRdp (KDE's RDP server) does not support RDP audio redirection yet (KDE bug 491295), so there is no
sound on the remote side when you access KDE Plasma through KRdp. This project provides a LAN audio
channel independent of KRdp / RDP: the Linux side sends the audio of an output device (a persistent
virtual sink is recommended) to the peer as Opus 10 ms frames over TCP; the peer (Windows / Linux)
plays it with a small native process and ships an NSH native tray/settings UI.
The sender side is split into **three independent processes**: a headless sender daemon, a sender
config GUI and a receiver GUI; the sender config GUI and receiver GUI are not merged (a local Linux
loopback test starts all three processes).
Both GUIs follow KRdp's monitor theme (KRdp's desktop entry `org.kde.krdpserver.desktop` uses the `krfb`
icon: dark monitor bezel + blue screen + white connection dots); our versions replace the screen content
with a white audio waveform — close in theme but not a copy — and differ by screen colour and top-right
badge: blue screen + small speaker badge (3 sound waves) for the sender, teal screen + small headphones
badge for the receiver. Both have a **language dropdown** in the top-right corner offering, in order,
中文, English, 日本語, Deutsch, Français, Italiano, Español, 한국어. Unless the user has picked a language
explicitly, the startup language is detected from the system locale (`LANG`/`LC_ALL`/`LANGUAGE`); an explicit
choice is saved to `~/.config/krdp-audio-relay/ui.json` and the window title follows it. The window title matches
the big heading at the top-left of the content: `KRdp Audio Relay · 发送端` / `KRdp Audio Relay · 接收端`
(English `KRdp Audio Relay · Sender` / `KRdp Audio Relay · Receiver`).

```
Apps ──► PipeWire sink "krdp_audio_relay" (KRdp Audio Relay (Remote))
                │ monitor
                ▼
        krdp-audio-relayd  (Linux, headless sender daemon, process 1)
          capture: libpulse-simple, 10 ms frames
          encode : Opus 10 ms / 48 kHz / stereo / 128 kbps (PCM optional)
          send   : TCP :47800 (the receiver connects)
           ▲                              │
           │ Unix socket + JSON           │ TCP :47800
           │ (config/status only)         ▼
  krdp-audio-relay-send-gui        krdp-audio-relay-recv-gui
  (Linux, sender config GUI,       (Windows / Linux, receiver GUI + tray,
   process 2)                       process 3)
                                      receiver engine: small jitter buffer (default 40 ms)
                                      → WASAPI / PulseAudio
```

There is also `krdp-audio-relay-recv` (headless receiver CLI) for plain script/regression tests; it can
replace the receiver GUI.

* For **trusted LAN / VPN only**: plaintext transport, no encryption and no public-internet
  traversal (design decision: no public internet for now).
* Forwards **playback audio only** (sink monitor); it does not capture microphones.
* The virtual sink is persistent but does not change the default output; which apps are routed to
  it is entirely up to you in the system mixer. Add your own loopback if you want local and remote
  sound at the same time; with no routing there is no remote audio.
* Single receiver connection; the receiver reconnects automatically after a disconnect.

## Layout

```
.github/workflows/ci.yml         GitHub Actions CI (Linux tests/GUI builds/.deb smoke test + Windows build; v* tags create GitHub Releases)
CHANGELOG.md                        release history (Keep a Changelog format)
AGENTS.md                           repository conventions (e.g. release notes Chinese first, then English)
Cargo.toml                          Rust workspace (core + CLI)
crates/krdp-audio-relay-core/             protocol, Opus/PCM codecs, Pulse/CPAL backends, sender daemon, receiver engine, IPC
crates/krdp-audio-relay-cli/              krdp-audio-relayd (sender daemon), krdp-audio-relay-recv (headless receiver)
ui-recv/                            NSH receiver GUI (Windows / Linux): tray + receiver control
ui-send/                            NSH sender config GUI (Linux): talks to the daemon over IPC only
contrib/pipewire/50-krdp-audio-relay.conf PipeWire virtual sink config
contrib/systemd/krdp-audio-relayd.service systemd user service
contrib/autostart/                  Linux desktop autostart (sender / receiver tray entries)
contrib/applications/               .desktop entries for both GUIs (icons / window matching)
contrib/icons/                      sender/receiver PNG + SVG icons
contrib/install-linux.sh            one-shot per-user Linux install script
contrib/build-deb.sh                Debian/Ubuntu .deb packaging script (templates in contrib/debian/, output in dist/)
contrib/arch/PKGBUILD               Arch Linux binary package recipe (krdp-audio-relay-bin, repackages the release .deb)
contrib/build-windows.bat           Windows receiver GUI release build script
contrib/windows/installer.iss       Windows installer (Inno Setup) script
LICENSE-MIT / LICENSE-APACHE        license texts (MIT OR Apache-2.0)
audio_http.py                       legacy browser HTTP audio stream (fallback only)
```

## Documentation

* [User guide](user-guide.en.md) ([中文](user-guide.md)): installation, first-time setup, both GUIs and the settings page, configuration options, CLI reference, autostart behavior and troubleshooting.
* [Development and architecture](development.en.md) ([中文](development.md)): architecture and process model, protocol, adaptive playout buffer and drift compensation, build and tests, benchmarks, packaging, CI and release flow.
* [CHANGELOG.md](../CHANGELOG.md): release history (Chinese first, then English).

## Key design decisions

| Item | Choice |
|---|---|
| Language | **Rust** (core + NSH UI, one language end to end; NSH is a Rust native UI framework) |
| UI | **NSH 0.9.0 native UI, two separate apps**: `krdp-audio-relay-recv-gui` (receiver + tray, Windows/Linux) and `krdp-audio-relay-send-gui` (sender config, Linux only); 8-language dropdown (中文/English/日本語/Deutsch/Français/Italiano/Español/한국어), KRdp monitor-theme icons (blue sender screen + 3-wave speaker badge / teal receiver screen + headphones badge) |
| Process model | **Three independent processes**: sender daemon `krdp-audio-relayd` + sender config GUI `krdp-audio-relay-send-gui` + receiver GUI `krdp-audio-relay-recv-gui`; the headless receiver CLI `krdp-audio-relay-recv` is separate. The sender config GUI and receiver GUI are not merged |
| Transport | **TCP**; the sender listens and the receiver connects (avoids inbound Windows firewall prompts and makes an SSH tunnel / TLS wrapper easy later) |
| Codec | **Opus** by default: 10 ms, 48 kHz stereo, CBR 128 kbps; `--codec pcm` switches to PCM s16le (debug / plain LAN) |
| Buffering | Receiver adaptive jitter buffer (target `buffer_ms`, default 40 ms): low-pass filtered buffer-level drift controller with whole-frame 1 ms crossfaded slips (±1000 ppm with no long-term underruns or drops); after an underrun it re-buffers to the target and fades in, with fade-out at the underrun edge; oldest whole frames are dropped only above `target + 150 ms` to bound latency |
| Sender structure | Headless `krdp-audio-relayd` (systemd user service) + separate `krdp-audio-relay-send-gui` frontend over a local Unix socket with JSON; the GUI can start/stop the daemon service |
| Latency display | The receiver reports its playout+device latency every 1 s via a `KIND_STATS` frame; the sender GUI shows "Latency (receiver)", the receiver GUI shows its local latency; neither GUI shows frame/byte counters |
| Virtual sink | Persistent via PipeWire config, not the default; the daemon captures `krdp_audio_relay.monitor` by default; the source can be changed in the sender config GUI |
| Public internet | Not supported in v1; use WireGuard / Tailscale / SSH tunnel if needed; the protocol header has room for upgrades |

## Protocol (v1, little-endian)

TCP frame header, 22 bytes:

```
0   4   magic = "KRDA"
4   2   version = 1
6   1   kind: 1=HELLO, 2=AUDIO, 3=BYE, 4=STATS
7   1   codec: 1=Opus, 2=PCM s16le
8   4   seq (u32)
12  8   timestamp (u64, 48 kHz sample counter, first sample of the frame)
20  2   payload_len (u16)
22  n   payload
```

* `HELLO` payload (10 B): `channels u8, frame_ms u8, sample_rate u32, bitrate u32`
* `AUDIO` payload: one 10 ms packet for Opus; 1920 B for PCM (480 frames × 2 channels × s16le)
* `STATS` payload (12 B, receiver → sender): `total_ms u32, queue_ms u32, device_ms u32` (little-endian), one frame per second, used by the sender GUI to show the peer latency
* Frame size is fixed at 10 ms = 480 samples/channel; `seq`/`timestamp` advance every frame

## Linux usage

### Build

```bash
cargo build --release --workspace
cargo build --release --manifest-path ui-recv/Cargo.toml    # receiver GUI (needs gtk4 dev package + NSH 0.9 crates)
cargo build --release --manifest-path ui-send/Cargo.toml    # sender config GUI (Linux, same requirements)
```

Dependencies: Rust (cargo), `libpulse` development files, `opus` development files (`opusic-sys`
builds bundled libopus with CMake by default), `gtk4` (NSH Linux backend). All of these are already
present on the current Arch machine.

### One-shot install (current user, no root required)

```bash
./contrib/install-linux.sh
```

The script builds and installs `krdp-audio-relayd`, `krdp-audio-relay-recv`,
`krdp-audio-relay-recv-gui` and `krdp-audio-relay-send-gui` into
`~/.local/bin`; installs `50-krdp-audio-relay.conf` into `~/.config/pipewire/pipewire.conf.d/`; installs and
enables the user service `krdp-audio-relayd.service`; installs the desktop autostart entries
`krdp-audio-relay-recv-gui.desktop` and `krdp-audio-relay-send-gui.desktop`, both `.desktop` application entries and the icons; and, if the current PipeWire session has no `krdp_audio_relay` sink yet, loads one
immediately with `pactl load-module module-null-sink` (the PipeWire config makes it persistent from
the next login on).

### Build a .deb package (Debian / Ubuntu, system-wide install)

```bash
./contrib/build-deb.sh
# output: dist/krdp-audio-relay_0.2.0_amd64.deb
sudo apt install ./dist/krdp-audio-relay_0.2.0_amd64.deb   # or sudo dpkg -i ...
```

The script builds the workspace and both NSH GUIs in release mode, then assembles a Debian package:
`--skip-build` reuses existing release binaries and `DEB_ARCH=arm64` overrides the architecture. It
uses `dpkg-deb` when available (Debian/Ubuntu) and falls back to a `tar + python3` ar archive on
distributions without it (e.g. Arch). Package contents:

* `/usr/bin/`: `krdp-audio-relayd`, `krdp-audio-relay-recv`, `krdp-audio-relay-recv-gui`, `krdp-audio-relay-send-gui`
* `/usr/lib/systemd/user/krdp-audio-relayd.service` (enabled globally via `systemctl --global enable` in postinst)
* `/etc/pipewire/pipewire.conf.d/50-krdp-audio-relay.conf` (virtual sink, conffile)
* `/usr/share/applications/` two desktop entries, `/etc/xdg/autostart/` two tray autostart entries (conffiles)
* `/usr/share/icons/hicolor/256x256/apps/` two icons
* `/usr/share/doc/krdp-audio-relay/`: Chinese/English READMEs, copyright, `LICENSE-MIT`, `LICENSE-APACHE`

Depends: `libc6, libpulse0, libgtk-4-1`; Recommends: `pipewire, pipewire-pulse | pulseaudio, systemd`.
Uninstall with `sudo apt remove krdp-audio-relay`. Arch users should use the PKGBUILD in the next
section; other non-Debian users can keep using the per-user `install-linux.sh` above.

### Arch Linux (PKGBUILD, system-wide install via pacman)

```bash
cd contrib/arch
makepkg -si                       # downloads the matching release .deb, builds and installs
```

`contrib/arch/PKGBUILD` extracts the GitHub release `krdp-audio-relay_<version>_amd64.deb` and repackages
it as the Arch package `krdp-audio-relay-bin` (x86_64; `-bin` marks a repackage of prebuilt binaries),
with files, dependencies and removal tracked by pacman (`sudo pacman -R krdp-audio-relay-bin`). The install script runs
`systemctl --global enable krdp-audio-relayd.service` (same as the `.deb` postinst); to start it right away
in the current session run:

```bash
systemctl --user daemon-reload
systemctl --user enable --now krdp-audio-relayd.service
```

Restart PipeWire or log out and back in to load the virtual sink. If GitHub is unreachable, place the
release `.deb` in `contrib/arch/` (same filename) and makepkg will use it after verifying sha256. If you
previously ran `install-linux.sh`, remove `~/.local/bin/krdp-audio-relay*`,
`~/.config/systemd/user/krdp-audio-relayd.service`,
`~/.config/pipewire/pipewire.conf.d/50-krdp-audio-relay.conf`, `~/.config/autostart/krdp-audio-relay-*`
and `~/.local/share/applications/org.aeroscis.krdpaudio.*` (plus the matching icons) first so the
per-user files do not shadow the package files.

Depends: `glibc libgcc libpulse cairo fontconfig glib2 graphene gtk4 harfbuzz pango systemd`;
optional (recommended): `pipewire`, `pipewire-pulse` (or `pulseaudio`).

### Manual run (without installing)

```bash
# 1) Make sure a virtual sink exists in the current session (or install the config into
#    pipewire.conf.d and restart PipeWire / log in again)
pactl load-module module-null-sink sink_name=krdp_audio_relay \
  sink_properties="device.description=KRdp_Audio_Relay_(Remote)"

# 2) Process 1: sender daemon (listens on 0.0.0.0:47800, captures krdp_audio_relay.monitor)
./target/debug/krdp-audio-relayd

# 3) In the Plasma volume mixer, route the audio you want to forward to "KRdp Audio Relay (Remote)"

# 4) Process 2: sender config GUI (Linux, tray-resident; closing hides to tray, quit from tray menu; exiting does not stop the daemon)
./ui-send/target/debug/krdp-audio-relay-send-gui

# 5) Process 3: receiver GUI (Windows / Linux, with tray; use 127.0.0.1:47800 for local loopback)
./ui-recv/target/debug/krdp-audio-relay-recv-gui

# Optional: headless receiver CLI (for pure command-line/script loopback without the receiver GUI)
./target/debug/krdp-audio-relay-recv --host 127.0.0.1 --port 47800 --output krdp_audio_relay_out --stats-interval 1
```

> Note: `pipewire-pulse`'s `module-null-sink` truncates `device.description` at spaces, so the
> runtime `pactl load-module` fallback shows up as `KRdp_Audio_Relay_(Remote)`; after installing the
> PipeWire drop-in and restarting PipeWire / logging in again, `50-krdp-audio-relay.conf` creates it with
> the full name `KRdp Audio Relay (Remote)`.

`krdp-audio-relayd` options: `--config PATH --socket PATH --bind ADDR --port PORT --source SOURCE --codec opus|pcm --bitrate BPS`.
The config file defaults to `~/.config/krdp-audio-relay/sender.json`; the control socket defaults to
`$XDG_RUNTIME_DIR/krdp-audio-relayd.sock` (override with `KRDP_AUDIO_RELAY_SOCKET`, `KRDP_AUDIO_RELAY_CONFIG_DIR`, etc.;
see `crates/krdp-audio-relay-core/src/config.rs`).

`krdp-audio-relay-recv` options: `--host --port --output SINK --buffer-ms 40 --duration SECONDS --wav FILE --stats-interval 1`.

### GUI notes (two independent GUI processes)

**Receiver GUI (`krdp-audio-relay-recv-gui`, Windows / Linux)**
* Tray icon (Plasma StatusNotifierItem): left click shows the main window; the menu has
  "显示主窗口 / 退出" (Show main window / Quit).
* Closing the window only hides it to the tray; use the tray menu "退出" (Quit) to exit the process.
* Enter the sender address / port / pre-buffer (10–500 ms, default 40, with a `?` tooltip) and click
  "连接" (Connect). On a successful start the config is saved to `~/.config/krdp-audio-relay/receiver.json`.
* **No output-device field**: audio always plays to the system default output device (`--output` remains
  only on the headless CLI for tests/advanced use).
* Shows only the connection state and latency (playout buffer + output device, refreshed every second);
  no frame counts, byte counts, queue or other internal counters.
* The top-right **gear button** opens the Settings page, which contains the UI language (中文, English, 日本語,
  Deutsch, Français, Italiano, Español, 한국어), the **Launch receiver at login** toggle, and the About information
  (software version `v0.2.0 · Receiver GUI`, project URL `https://github.com/Aeroscis/krdp-audio-relay`, UI
  framework, transport protocol, license MIT OR Apache-2.0 and description). Changing the language applies and
  saves (`ui.json`) immediately; the window title, UI text and tray menu update accordingly.
* **Launch at login (receiver)**: on Linux it writes/hides `~/.config/autostart/krdp-audio-relay-recv-gui.desktop`
  (`Hidden=true` overrides a system-wide `/etc/xdg/autostart` entry); on Windows it writes/deletes the
  `KrdpAudioRelayReceiver` value under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`. The settings page shows
  the real current state.
* Contains no sender-side configuration or daemon control.

**Sender config GUI (`krdp-audio-relay-send-gui`, Linux only)**
* Separate tray-resident process (blue icon; left click shows the main window, the tray menu has
  "Show main window / Quit"; closing the window only hides it to the tray, quit from the tray menu; quitting
  the GUI does not stop the daemon). The install script also installs its autostart entry
  `krdp-audio-relay-send-gui.desktop`. The top-right **gear button** opens the Settings page, which contains the
  UI language (the same eight languages, auto-selected from locale at startup), **Launch sender config at login**
  (writes/hides `~/.config/autostart/krdp-audio-relay-send-gui.desktop`), **Start sender daemon at login (systemd)**
  (managed with `systemctl --user enable/disable krdp-audio-relayd.service`) and the About information (version
  `v0.2.0 · Sender config GUI`, project URL, UI framework, transport protocol, license MIT OR Apache-2.0 and description).
* All editable settings are shown: capture source, listen address, listen port, codec (Combobox:
  Opus / PCM s16le) and Opus bitrate; each label has a `?` hover tooltip.
* **Start / stop sender button**: shows "启动发送端 / Start sender" while the daemon is not running;
  clicking it saves the current form and starts `krdp-audio-relayd.service` (systemd user service), or in
  a development setup without the service file falls back to a transient `systemd-run --user
  --unit=krdp-audio-relayd` unit. While running it shows "停止发送端 / Stop sender". When the daemon is
  not running the form is loaded from `sender.json` / defaults and Save & apply writes the file.
* "保存并应用 / Save & apply" sits at the bottom-right **below all settings** and saves the whole
  configuration: with the daemon running it uses Unix-socket `set_config` (rewrites `sender.json`, rebinds
  port/bind immediately, applies source/codec to new connections); with the daemon stopped it writes the file.
* Status rows show only listen address / receiver connection / latency (reported by the receiver via
  `STATS`) — no frame/byte counters.
* Fully decoupled from the receiver GUI: with both running there are three independent processes
  (daemon + send-gui + recv-gui); a Linux local loopback test should start all three (or use the headless
  CLI in place of recv-gui).

**Icons**: the theme comes from KRdp's desktop entry icon `krfb` (monitor + dark bezel + blue screen); our
versions replace the screen content with a white audio waveform and differ only by screen colour and the
top-right circular badge: blue screen + dark-blue small speaker badge (with 3 sound waves) for the sender,
teal screen + dark-teal small headphones badge for the receiver. The icons are used for
the window title bar (via `.desktop` + the hicolor icon theme), Linux launchers and NSH packaging; plain
Windows `cargo build` embeds `assets/icon.ico` via `ui-recv/build.rs` + `winresource`.

## Windows usage

The Windows side (`cpal` WASAPI output plus the NSH Win32 tray/window) completed its first build and
manual verification on 2026-12-20: build script / plain cargo build, connecting to a Linux sender and
playback, tray and close-to-tray behavior, config persistence
(`%APPDATA%\krdp-audio-relay\receiver.json`), language switch and `winresource` icon embedding were
all verified. Every GitHub Release ships two Windows packages: the portable
`krdp-audio-relay_<version>_windows-x64.zip` (receiver GUI + CLI) and the Inno Setup installer
`krdp-audio-relay_<version>_windows-x64_setup.exe` (script in `contrib/windows/installer.iss`;
installs per-user with a Start Menu entry and an optional desktop shortcut). Steps (any method):

**Method A: build script (recommended)**

1. Install Rust (MSVC toolchain; edition 2024 requires Rust ≥ 1.85) and Visual Studio Build Tools
   (C++ workload); the bundled build of `opusic-sys` also needs CMake (usually included with VS,
   otherwise `winget install Kitware.CMake`).
2. Copy the whole repository to Windows and from the repository root run:

   ```powershell
   contrib\build-windows.bat
   ```

   The script locates the Windows SDK `rc.exe` (sets `RC_PATH`) and builds the release workspace and
   the receiver GUI.

**Method B: plain cargo (no NSH CLI required)**

1. Prepare the MSVC toolchain, Build Tools and CMake as above.
2. From the repository root:

   ```powershell
   cargo build --release --manifest-path ui-recv\Cargo.toml
   ```

3. Run `ui-recv\target\release\krdp-audio-relay-recv-gui.exe`. When the window appears, enter the Linux machine's LAN
   IP (e.g. `192.168.1.100`) and port `47800`, then click "连接" (Connect). If Windows shows a firewall
   prompt on first run, the receiver is making an **outbound** connection, so allowing or cancelling
   it both work. Closing the window hides it to the system tray; exit from the tray menu "退出".

**Method C: NSH packaging**

```powershell
nsh package ui-recv --target windows
```

Produces `.nsh\out\KRdp Audio Relay Receiver\KRdp Audio Relay Receiver.exe` plus a zip and install script
(requires the NSH CLI and the local Rust/VS toolchain). Because the `ui-recv` crate depends on
`../crates/krdp-audio-relay-core` via a relative path, keep the repository layout when packaging. Only the
receiver GUI runs on Windows; the sender daemon and sender config GUI are Linux-only.

Note: `cpal` opens the system default output device for 48 kHz stereo f32 (if a device/driver does not
support that format, `last_error` shows the error). Other Windows versions or unusual audio drivers
have not been covered individually. The NSH window/tray/icons/language switch have also been tested
working on Linux.

## Automated tests and performance (2026-12-20, Linux)

* `cargo test --workspace` is green: 12 core unit tests passed (1 ignored) and 1 test in
  `tests/ab_compare.rs` passed (1 ignored). Coverage includes ±200/±1000 ppm clock drift, 2-frame
  burst arrival, zero drift, re-buffering after an underrun, the `target + 150 ms` latency cap,
  crossfaded slips and left/right channel alignment (`slips_keep_left_and_right_channels_aligned`).
* A/B simulation (old fixed buffer vs new adaptive buffer, 600 s, 40 ms target): at ±200/±1000 ppm
  drift the old buffer had 7–56 underruns/drops while the new one had 0; after a 100 ms network stall
  the old buffer kept underrunning 4–5 times while the new one re-buffered after the single stall-time
  underrun and then had 0. `live_link_old_vs_new` (ignored by default) repeats this on a live link.
* Render throughput (ignored benchmark): 40000 frames × 10 ms of audio in 2.073 s on debug (193×
  real-time) and 0.069 s on release (5768× real-time) — one 48 kHz stereo stream uses about 0.017% of
  one CPU core. Run with:
  `cargo test -p krdp-audio-relay-core --release --lib render_throughput -- --ignored --nocapture`.

## Local loopback test results (2026-12-19, Linux)

Environment: PipeWire + pipewire-pulse, no hardware output (the KDE session only had `auto_null`; two
test sinks `krdp_audio_relay` / `krdp_audio_relay_out` were created with `pactl load-module module-null-sink`).
Path: `paplay --device=krdp_audio_relay tone.wav` → `krdp-audio-relayd` (captures `krdp_audio_relay.monitor`, Opus) →
TCP 127.0.0.1:47800 → `krdp-audio-relay-recv --output krdp_audio_relay_out` → capture from
`krdp_audio_relay_out.monitor` / also record with `--wav`.

* 440 Hz, 3.00 s test tone: `recv.wav` shows 440.0 Hz, 3.01 s; the recording from
  `krdp_audio_relay_out.monitor` also shows 440.0 Hz, 3.01 s.
* 100 frames/s were sent continuously; the receiver's `recv/decoded/played` matched (8 s test:
  800/800/798); apart from one prefill underrun at startup there were no dropped frames or underruns;
  the receiver queue stayed at 0–20 ms, Pulse device latency around 10–17 ms, and
  `est_playout_latency` ≈ 13–34 ms (not counting the 10 ms sender capture fragment delay), so total
  latency is on the order of tens of milliseconds — far below the tens of seconds of the browser
  HTTP stream.
* `{"cmd":"status"}` / `{"cmd":"set_config",...}` were exercised over `krdp-audio-relayd`'s Unix socket:
  the config GUI control channel works, and the daemon persists `sender.json` and rebuilds the listener.
* NSH GUI (now two separate apps): `ui-recv` and `ui-send` both pass `cargo build` on Linux; transient
  systemd user units were used to run the three processes (`krdp-audio-relayd` +
  `krdp-audio-relay-send-gui` + `krdp-audio-relay-recv-gui`) at the same time; the receiver GUI's GTK window
  and process are stable and its tray registers with Plasma via StatusNotifierItem
  (`org.kde.StatusNotifierItem-<pid>-1/StatusNotifierItem`), with no warnings in the log.
* GUI iteration (2026-12-19 evening, screenshot-verified): the sender title bar shows the KRdp monitor-theme icon
  (blue screen + 3-wave speaker badge) and the receiver the teal screen + headphones badge; the window title
  matches the big content heading (`KRdp Audio Relay · 发送端/接收端`); the Chinese/English switch updates the window title and UI text (persisted in
  `ui.json`); the sender's "Stop sender" / "Save & apply" placement is correct and the long status no longer
  overlaps/wraps badly; the receiver has no output-device input and shows the pre-buffer field and latency.
  Latency feedback measured: while a CLI receiver reported `est_playout_latency≈22 ms`, the daemon `status`
  showed `peer_total_ms=18, peer_queue_ms=0, peer_device_ms=18`. GUI button clicks (start/stop, connect),
  tooltip hover and Windows behavior have not been automated-tested.

## Security boundary

* Plaintext TCP, no authentication and no encryption. Use it only on a trusted LAN; do not map port
  47800 to the public internet.
* For cross-internet use, tunnel it through WireGuard / Tailscale / SSH; or add TLS 1.3 + a pre-shared
  key/certificate on top of TCP later. The protocol version and header already reserve room for
  upgrades.

## Known issues / roadmap

* Direct public-internet use (TLS, authentication, NAT traversal) is not implemented.
* The Windows build and basic usage have been verified (see above); other Windows versions/audio
  drivers have not been covered individually.
* The receiver GUI always plays to the system default output device; choosing another output is only
  available through the headless CLI's `--output`.
* The sender GUI's start/stop button relies on a systemd user session; without systemd start
  `krdp-audio-relayd` manually.
* If KDE shows "no audio device" on the sender machine, that's because the SDDM greeter holds the seat
  and the `/dev/snd` ACL only grants `sddm` (add your user to the `audio` group and log in again to
  restore hardware sound-card access); it is unrelated to this tool's virtual sink capture.
* `audio_http.py` is the early browser version (high latency, needs a browser); kept only as an
  emergency fallback.

## License

This project is dual-licensed under **MIT OR Apache-2.0**, at your option. Full texts are in
`LICENSE-MIT` and `LICENSE-APACHE` at the repository root.

## Development and branch model

* `develop`: day-to-day development branch; all features, fixes and documentation changes land here
  first, and it should stay buildable and testable.
* `main`: release branch, no direct feature development; updated only by merging `develop`, and used
  to tag releases and publish versions.
* Release flow: verify on `develop` → merge into `main` → tag `vX.Y.Z` on `main` → push `main` and
  the tag (then merge `main` back into `develop` to keep them in sync).
