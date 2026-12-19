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
DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
APP_DIR="${DATA_HOME}/applications"
ICON_DIR="${DATA_HOME}/icons/hicolor/256x256/apps"

mkdir -p "${BIN_DIR}" "${PW_DIR}" "${UNIT_DIR}" "${AUTOSTART_DIR}" "${APP_DIR}" "${ICON_DIR}"

echo "[install] building core + CLI (release)..."
(cd "${REPO}" && cargo build --release --workspace)

echo "[install] building NSH receiver GUI (release)..."
if (cd "${REPO}" && cargo build --release --manifest-path ui-recv/Cargo.toml); then
    install -m 755 "${REPO}/ui-recv/target/release/krdp-audio-relay-recv-gui" "${BIN_DIR}/krdp-audio-relay-recv-gui"
else
    echo "[install] WARNING: receiver GUI build failed; skipping krdp-audio-relay-recv-gui (daemon and CLI are still installed)" >&2
fi

echo "[install] building NSH sender config GUI (release)..."
if (cd "${REPO}" && cargo build --release --manifest-path ui-send/Cargo.toml); then
    install -m 755 "${REPO}/ui-send/target/release/krdp-audio-relay-send-gui" "${BIN_DIR}/krdp-audio-relay-send-gui"
else
    echo "[install] WARNING: sender config GUI build failed; skipping krdp-audio-relay-send-gui" >&2
fi

install -m 755 "${REPO}/target/release/krdp-audio-relayd" "${BIN_DIR}/krdp-audio-relayd"
install -m 755 "${REPO}/target/release/krdp-audio-relay-recv" "${BIN_DIR}/krdp-audio-relay-recv"
install -m 644 "${REPO}/contrib/pipewire/50-krdp-audio-relay.conf" "${PW_DIR}/50-krdp-audio-relay.conf"
install -m 644 "${REPO}/contrib/systemd/krdp-audio-relayd.service" "${UNIT_DIR}/krdp-audio-relayd.service"
install -m 644 "${REPO}/contrib/autostart/krdp-audio-relay-recv-gui.desktop" "${AUTOSTART_DIR}/krdp-audio-relay-recv-gui.desktop"
install -m 644 "${REPO}/contrib/autostart/krdp-audio-relay-send-gui.desktop" "${AUTOSTART_DIR}/krdp-audio-relay-send-gui.desktop"
install -m 644 "${REPO}/contrib/applications/org.aeroscis.krdpaudio.sender.desktop" "${APP_DIR}/org.aeroscis.krdpaudio.sender.desktop"
install -m 644 "${REPO}/contrib/applications/org.aeroscis.krdpaudio.receiver.desktop" "${APP_DIR}/org.aeroscis.krdpaudio.receiver.desktop"
install -m 644 "${REPO}/contrib/icons/org.aeroscis.krdpaudio.sender.png" "${ICON_DIR}/krdp-audio-relay-sender.png"
install -m 644 "${REPO}/contrib/icons/org.aeroscis.krdpaudio.receiver.png" "${ICON_DIR}/krdp-audio-relay-receiver.png"

# Make the sink usable in the current PipeWire session immediately; the
# drop-in above makes it persistent after the next PipeWire restart / login.
if command -v pactl >/dev/null 2>&1; then
    if ! pactl list short sinks 2>/dev/null | awk '{print $2}' | grep -qx 'krdp_audio_relay'; then
        pactl load-module module-null-sink sink_name=krdp_audio_relay \
            sink_properties="device.description=KRdp_Audio_Relay_(Remote)" >/dev/null || true
    fi
fi

if command -v systemctl >/dev/null 2>&1; then
    systemctl --user daemon-reload
    systemctl --user enable --now krdp-audio-relayd.service
fi

(command -v kbuildsycoca6 >/dev/null 2>&1 && kbuildsycoca6 --noincremental >/dev/null 2>&1) || true
echo "[install] done."
echo "  binaries : ${BIN_DIR}/krdp-audio-relayd, krdp-audio-relay-recv, krdp-audio-relay-recv-gui, krdp-audio-relay-send-gui"
echo "  sink     : $(pactl list short sinks 2>/dev/null | awk '$2=="krdp_audio_relay"{print $2" (id "$1")"}' || true)"
echo "  service  : $(systemctl --user is-active krdp-audio-relayd.service 2>/dev/null || true)"
echo "  next     : route apps to \"KRdp Audio Relay (Remote)\" in your mixer, then connect the receiver to this machine's LAN IP:47800"
