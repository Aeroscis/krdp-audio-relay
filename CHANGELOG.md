# Changelog

All notable changes to KRdp Audio Relay are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - 2026-12-20

First public release. KRdp (KDE's RDP server) does not support RDP audio redirection yet
(KDE bug 491295), so this project provides an independent LAN audio channel for KDE Plasma
accessed through KRdp.

### Added

- Three independent sender/peer processes: headless sender daemon `krdp-audio-relayd`,
  sender configuration GUI `krdp-audio-relay-send-gui` (Linux), and receiver GUI
  `krdp-audio-relay-recv-gui` (Windows/Linux, tray + receiver controls), plus the headless
  receiver CLI `krdp-audio-relay-recv`.
- TCP transport (sender listens on 47800, receiver connects) with Opus 10 ms / 48 kHz /
  stereo / CBR 128 kbps by default, and optional PCM s16le.
- Adaptive receiver jitter buffer (default target 40 ms, configurable 10–500 ms): low-pass
  filtered buffer-level drift compensation with whole-stereo-frame 1 ms crossfaded slips,
  re-buffering and fades around underruns, and a hard latency cap at target + 150 ms.
- Two NSH 0.9 native GUIs with tray residency, close-to-tray, 8 UI languages (中文, English,
  日本語, Deutsch, Français, Italiano, Español, 한국어) with locale auto-detection, `?` hover
  tooltips, About pages and receiver latency feedback (`STATS`) to the sender.
- Sender config GUI controls over Unix-socket JSON IPC: capture source, bind address/port,
  codec, Opus bitrate, start/stop sender via systemd user service, Save & apply.
- Persistent PipeWire virtual sink `krdp_audio_relay` ("KRdp Audio Relay (Remote)"), systemd
  user service, desktop entries, autostart entries and KRdp monitor-theme icons.
- Linux installers: per-user `contrib/install-linux.sh` and Debian/Ubuntu packaging via
  `contrib/build-deb.sh` (uses `dpkg-deb` when available, tar+python3 ar fallback otherwise).
- Windows release build script `contrib/build-windows.bat` (locates SDK `rc.exe` for
  `winresource` and builds the workspace + receiver GUI); verified on Windows.
- GitHub Actions CI: Linux tests, release builds of both GUIs and `.deb` packaging, plus a
  Windows release build; artifacts uploaded.
- Test and benchmark suite: drift compensation (±200/±1000 ppm), burst arrival, zero drift,
  underrun re-buffering, latency cap, crossfaded slips, stereo channel alignment, an A/B
  harness against the previous playout buffer, and a render-throughput benchmark
  (~5768× real-time in release, ~193× in debug).

### Known limitations

- Plaintext TCP without authentication or encryption; intended for trusted LAN/VPN only
  (use WireGuard/Tailscale/SSH tunnel for WAN).
- Playback monitor capture only (no microphone); single receiver connection.
- Sender daemon and sender config GUI are Linux-only; the receiver GUI uses the system
  default output device.
- Tested on Linux and one Windows setup; other Windows versions or unusual audio drivers
  have not been verified individually.

### License

Dual-licensed under MIT OR Apache-2.0; see `LICENSE-MIT` and `LICENSE-APACHE`.
