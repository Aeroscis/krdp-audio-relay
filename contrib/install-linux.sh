#!/usr/bin/env bash
# Build and install KRdp Audio Relay for the current user (no root required).
# Usage: ./contrib/install-linux.sh
set -euo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN_DIR="${HOME}/.local/bin"
CFG_HOME="${XDG_CONFIG_HOME:-$HOME/.config}"
PW_DIR="${CFG_HOME}/pipewire/pipewire.conf.d"
UNIT_DIR="${CFG_HOME}/systemd/user"
AUTOSTART_DIR="${CFG_HOME}/autostart"

mkdir -p "${BIN_DIR}" "${PW_DIR}" "${UNIT_DIR}" "${AUTOSTART_DIR}"

echo "[install] building core + CLI (release)..."
(cd "${REPO}" && cargo build --release --workspace)

echo "[install] building NSH UI (release)..."
if (cd "${REPO}" && cargo build --release --manifest-path ui/Cargo.toml); then
    install -m 755 "${REPO}/ui/target/release/krdp-audio-ui" "${BIN_DIR}/krdp-audio-ui"
else
    echo "[install] WARNING: UI build failed; skipping krdp-audio-ui (daemon and CLI are still installed)" >&2
fi

install -m 755 "${REPO}/target/release/krdp-audiod" "${BIN_DIR}/krdp-audiod"
install -m 755 "${REPO}/target/release/krdp-audio-recv" "${BIN_DIR}/krdp-audio-recv"
install -m 644 "${REPO}/contrib/pipewire/50-krdp-audio.conf" "${PW_DIR}/50-krdp-audio.conf"
install -m 644 "${REPO}/contrib/systemd/krdp-audiod.service" "${UNIT_DIR}/krdp-audiod.service"
install -m 644 "${REPO}/contrib/autostart/krdp-audio-ui.desktop" "${AUTOSTART_DIR}/krdp-audio-ui.desktop"

# Make the sink usable in the current PipeWire session immediately; the
# drop-in above makes it persistent after the next PipeWire restart / login.
if command -v pactl >/dev/null 2>&1; then
    if ! pactl list short sinks 2>/dev/null | awk '{print $2}' | grep -qx 'krdp_audio'; then
        pactl load-module module-null-sink sink_name=krdp_audio \
            sink_properties="device.description=KRdp_Audio_Relay_(Remote)" >/dev/null || true
    fi
fi

if command -v systemctl >/dev/null 2>&1; then
    systemctl --user daemon-reload
    systemctl --user enable --now krdp-audiod.service
fi

echo "[install] done."
echo "  binaries : ${BIN_DIR}/krdp-audiod, krdp-audio-recv, krdp-audio-ui"
echo "  sink     : $(pactl list short sinks 2>/dev/null | awk '$2=="krdp_audio"{print $2" (id "$1")"}' || true)"
echo "  service  : $(systemctl --user is-active krdp-audiod.service 2>/dev/null || true)"
echo "  next     : route apps to \"KRdp Audio Relay (Remote)\" in your mixer, then connect the receiver to this machine's LAN IP:47800"
