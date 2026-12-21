# KRdp Audio Relay Development and Architecture

> [中文](development.md) | English · User guide: [user-guide.en.md](user-guide.en.md)

## 1. Architecture and process model

The sender side is split into three independent processes; the receiver runs separately:

| Process | Platform | Role |
|---|---|---|
| `krdp-audio-relayd` | Linux | Headless sender daemon: capture monitor → encode → TCP listen/send; Unix-socket JSON IPC |
| `krdp-audio-relay-send-gui` | Linux | Sender config GUI: reads/writes config over IPC, starts/stops daemon; tray-resident |
| `krdp-audio-relay-recv-gui` | Windows / Linux | Receiver GUI: connect/disconnect, buffer config, tray, latency display |
| `krdp-audio-relay-recv` | Windows / Linux | Headless receiver CLI for scripts/regression/WAV recording |

Layout:

```
crates/krdp-audio-relay-core/   protocol, Opus/PCM codecs, config, i18n, autostart, IPC, sender/receiver engines, Pulse backend
crates/krdp-audio-relay-cli/    daemon and headless receiver CLI binaries
ui-send/                        NSH sender config GUI (own workspace, path dependency on core)
ui-recv/                        NSH receiver GUI (own workspace, path dependency on core)
contrib/                        Linux installer, .deb packaging, Windows build and Inno Setup scripts, desktop/icons
.github/workflows/ci.yml        GitHub Actions CI
```

## 2. Protocol (v1, little-endian)

TCP header, 22 bytes: `magic "KRDA" (4) | version=1 (u16) | kind (u8) | codec (u8) | seq (u32) |
timestamp (u64, 48 kHz sample counter) | payload_len (u16, 22) | payload`.

* `kind`: 1=HELLO, 2=AUDIO, 3=BYE, 4=STATS
* `codec`: 1=Opus (10 ms packet), 2=PCM s16le (1920 B = 480 frames × 2 channels)
* `HELLO` payload (10 B): `channels u8, frame_ms u8, sample_rate u32, bitrate u32`
* `STATS` payload (12 B, receiver → sender): `total_ms u32, queue_ms u32, device_ms u32`, one frame per second
* Sender listens on TCP (default `0.0.0.0:47800`), receiver connects outbound; receiver reconnects
  automatically after a disconnect; one receiver connection at a time.

## 3. Adaptive playout buffer and drift compensation (`receiver.rs`)

* Target buffer `buffer_ms` (default 40 ms, 10–500 ms); playback starts and re-buffers after an underrun
  only once the target is queued.
* Drift controller: low-pass filters the buffer level (per-channel frames) with a 1 s time constant and
  integrates the error (`DRIFT_GAIN=0.5`); when the accumulator reaches 1 it triggers a slip. ±1000 ppm
  drift does not accumulate over time.
* A slip moves **whole stereo frames** (`FRAME_CH=2` interleaved samples) with a 1 ms per-channel linear
  crossfade: Drop consumes one extra frame when the buffer is high, Dup repeats one frame when it is low.
  Minimum spacing is 3 ms (max correction ≈ 6900 ppm). Slips must always move an even number of
  interleaved samples, otherwise left/right parity flips.
* Underrun: fade the last 64 samples of the current output to silence, mark playback stopped and wait for
  re-buffering; fade in on resume.
* Latency cap: above `target + 150 ms`, drop oldest whole frames down to the target once.
* The receiver also tracks `slips`, `peak_queued_ms`, `max_arrival_gap_ms`, `late_frames` (printed by CLI).

## 4. Building

```bash
cargo build --release --workspace                                # core + CLI
cargo build --release --manifest-path ui-recv/Cargo.toml         # receiver GUI (needs gtk4 dev packages)
cargo build --release --manifest-path ui-send/Cargo.toml         # sender config GUI
```

Dependencies: Rust (edition 2024 requires ≥ 1.85), `libpulse` development files, `opus` (`opusic-sys`
builds bundled libopus with CMake by default), `gtk4` (NSH Linux backend). On Windows install the MSVC
toolchain, VS Build Tools C++ workload and CMake, then run `contrib/build-windows.bat` (locates the Windows
SDK `rc.exe` and sets `RC_PATH`).

## 5. Tests and benchmarks

```bash
cargo test --workspace
# A/B comparison (legacy fixed buffer vs adaptive buffer):
cargo test -p krdp-audio-relay-core --release --test ab_compare -- --nocapture
# Render throughput benchmark (ignored by default):
cargo test -p krdp-audio-relay-core --release --lib render_throughput -- --ignored --nocapture
```

* Unit tests: ±200/±1000 ppm drift, burst arrival, zero drift, underrun re-buffering, 150 ms cap,
  crossfaded slips, stereo channel alignment, Linux autostart file handling, etc.
* A/B simulation (600 s): at ±200/±1000 ppm the old buffer had 7–56 underruns/drops, the new one 0; after
  a 100 ms stall the old buffer kept underrunning 4–5 times, the new one had 0 after the stall.
* Throughput: release renders 40000 frames × 10 ms in ~0.069 s (5768× real-time, ~0.017% of one core),
  debug 193×.

## 6. Packaging

* **Linux .deb**: `contrib/build-deb.sh` builds release binaries and assembles `/usr/bin`,
  systemd user unit, PipeWire drop-in, desktop/autostart entries, icons, docs and licenses. It uses
  `dpkg-deb` when available and falls back to a `tar + python3` ar archive otherwise. Supports
  `--skip-build` and `DEB_ARCH=`.
* **Arch Linux**: `contrib/arch/PKGBUILD` repackages the release `.deb` as `krdp-audio-relay-bin` (x86_64;
  `-bin` marks a repackage of prebuilt binaries) with Arch dependency names, licenses under
  `/usr/share/licenses/krdp-audio-relay-bin/`, `backup` entries for config files, and a
  `krdp-audio-relay-bin.install` scriptlet that runs
  `systemctl --global enable krdp-audio-relayd.service` on install and disables it on pre-remove; the
  release binaries are already stripped, so it sets `!strip !debug`. Install with `makepkg -si`, remove
  with `sudo pacman -R krdp-audio-relay-bin`.
* **Windows**: `contrib/build-windows.bat` builds the workspace and receiver GUI; releases ship a portable
  zip and an Inno Setup installer (`contrib/windows/installer.iss`).
* Autostart paths: Linux `~/.config/autostart/*.desktop` (disabled via `Hidden=true`); Windows
  `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`; daemon autostart via
  `systemctl --user enable/disable krdp-audio-relayd.service`.

## 7. CI and releases

GitHub Actions (`.github/workflows/ci.yml`):

* Linux job: `cargo test --workspace` → release build of workspace and both GUIs → `build-deb.sh --skip-build`
  → install/smoke-test the `.deb` → upload `.deb`.
* Windows job: `contrib\build-windows.bat` → portable zip + installer → upload artifacts.
* Release job (`v*` tags only): downloads artifacts, extracts the matching `CHANGELOG.md` section (Chinese
  first, then English), recreates the GitHub Release and uploads the `.deb` and Windows assets.
* Note: new GitHub repositories use SHA-256 object format; the workflow uses `actions/checkout@v7` for support.

Release flow: verify on `develop` → update `CHANGELOG.md` → merge to `main` → tag `vX.Y.Z` on `main` →
push `main` and the tag → merge `main` back into `develop`. See `AGENTS.md` for conventions.

## 8. License

MIT OR Apache-2.0 (see `LICENSE-MIT` and `LICENSE-APACHE`).
