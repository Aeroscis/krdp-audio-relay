#!/usr/bin/env bash
# Build a Debian/Ubuntu .deb package for KRdp Audio Relay.
#
# Usage:
#   ./contrib/build-deb.sh            # build release binaries, then package
#   ./contrib/build-deb.sh --skip-build  # reuse existing release binaries
#   DEB_ARCH=arm64 ./contrib/build-deb.sh
#
# Output: dist/krdp-audio-relay_<version>_<arch>.deb
#
# Uses dpkg-deb when available (Debian/Ubuntu). On other distributions (e.g.
# Arch) without dpkg, falls back to building the ar archive with tar + python3.
set -euo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PKG="krdp-audio-relay"
SKIP_BUILD=0
if [ "${1:-}" = "--skip-build" ]; then
    SKIP_BUILD=1
elif [ -n "${1:-}" ]; then
    echo "usage: $0 [--skip-build]" >&2
    exit 2
fi

VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "${REPO}/crates/krdp-audio-relay-core/Cargo.toml" | head -n 1)"
if [ -z "${VERSION}" ]; then
    echo "[deb] cannot read version from crates/krdp-audio-relay-core/Cargo.toml" >&2
    exit 1
fi

if [ -n "${DEB_ARCH:-}" ]; then
    ARCH="${DEB_ARCH}"
elif command -v dpkg >/dev/null 2>&1; then
    ARCH="$(dpkg --print-architecture)"
else
    case "$(uname -m)" in
        x86_64) ARCH=amd64 ;;
        aarch64) ARCH=arm64 ;;
        armv7l) ARCH=armhf ;;
        *) ARCH="$(uname -m)" ;;
    esac
fi

OUT_DIR="${REPO}/dist"
OUT="${OUT_DIR}/${PKG}_${VERSION}_${ARCH}.deb"

if [ "${SKIP_BUILD}" -eq 0 ]; then
    echo "[deb] building core + CLI (release)..."
    (cd "${REPO}" && cargo build --release --workspace)
    echo "[deb] building NSH receiver GUI (release)..."
    (cd "${REPO}" && cargo build --release --manifest-path ui-recv/Cargo.toml)
    echo "[deb] building NSH sender config GUI (release)..."
    (cd "${REPO}" && cargo build --release --manifest-path ui-send/Cargo.toml)
fi

BINARIES=(
    "${REPO}/target/release/krdp-audio-relayd"
    "${REPO}/target/release/krdp-audio-relay-recv"
    "${REPO}/ui-recv/target/release/krdp-audio-relay-recv-gui"
    "${REPO}/ui-send/target/release/krdp-audio-relay-send-gui"
)
for b in "${BINARIES[@]}"; do
    if [ ! -f "${b}" ]; then
        echo "[deb] missing release binary: ${b} (run without --skip-build first)" >&2
        exit 1
    fi
done

STAGE="$(mktemp -d)"
TMP_PKG="$(mktemp -d)"
chmod 755 "${STAGE}"
trap 'rm -rf "${STAGE}" "${TMP_PKG}"' EXIT

# Binaries (/usr/bin)
install -Dm755 "${REPO}/target/release/krdp-audio-relayd" "${STAGE}/usr/bin/krdp-audio-relayd"
install -Dm755 "${REPO}/target/release/krdp-audio-relay-recv" "${STAGE}/usr/bin/krdp-audio-relay-recv"
install -Dm755 "${REPO}/ui-recv/target/release/krdp-audio-relay-recv-gui" "${STAGE}/usr/bin/krdp-audio-relay-recv-gui"
install -Dm755 "${REPO}/ui-send/target/release/krdp-audio-relay-send-gui" "${STAGE}/usr/bin/krdp-audio-relay-send-gui"

# Systemd user service (enabled globally by postinst for all users)
install -Dm644 "${REPO}/contrib/debian/krdp-audio-relayd.service" \
    "${STAGE}/usr/lib/systemd/user/krdp-audio-relayd.service"

# PipeWire virtual sink (system-wide drop-in)
install -Dm644 "${REPO}/contrib/pipewire/50-krdp-audio-relay.conf" \
    "${STAGE}/etc/pipewire/pipewire.conf.d/50-krdp-audio-relay.conf"

# Desktop entries and autostart entries (package-specific /usr/bin paths)
install -Dm644 "${REPO}/contrib/debian/desktop/org.aeroscis.krdpaudio.sender.desktop" \
    "${STAGE}/usr/share/applications/org.aeroscis.krdpaudio.sender.desktop"
install -Dm644 "${REPO}/contrib/debian/desktop/org.aeroscis.krdpaudio.receiver.desktop" \
    "${STAGE}/usr/share/applications/org.aeroscis.krdpaudio.receiver.desktop"
install -Dm644 "${REPO}/contrib/debian/desktop/krdp-audio-relay-send-gui.desktop" \
    "${STAGE}/etc/xdg/autostart/krdp-audio-relay-send-gui.desktop"
install -Dm644 "${REPO}/contrib/debian/desktop/krdp-audio-relay-recv-gui.desktop" \
    "${STAGE}/etc/xdg/autostart/krdp-audio-relay-recv-gui.desktop"

# Icons
install -Dm644 "${REPO}/contrib/icons/krdp-audio-relay-sender.png" \
    "${STAGE}/usr/share/icons/hicolor/256x256/apps/krdp-audio-relay-sender.png"
install -Dm644 "${REPO}/contrib/icons/krdp-audio-relay-receiver.png" \
    "${STAGE}/usr/share/icons/hicolor/256x256/apps/krdp-audio-relay-receiver.png"

# Documentation and licenses
install -Dm644 "${REPO}/README.md" "${STAGE}/usr/share/doc/krdp-audio-relay/README.md"
install -Dm644 "${REPO}/docs/README.en.md" "${STAGE}/usr/share/doc/krdp-audio-relay/README.en.md"
install -Dm644 "${REPO}/contrib/debian/copyright" "${STAGE}/usr/share/doc/krdp-audio-relay/copyright"
install -Dm644 "${REPO}/LICENSE-MIT" "${STAGE}/usr/share/doc/krdp-audio-relay/LICENSE-MIT"
install -Dm644 "${REPO}/LICENSE-APACHE" "${STAGE}/usr/share/doc/krdp-audio-relay/LICENSE-APACHE"

# Package metadata and maintainer scripts
mkdir -p "${STAGE}/DEBIAN"
INSTALLED_SIZE="$(du -sk --exclude=DEBIAN "${STAGE}" | awk '{print $1}')"
sed \
    -e "s/@VERSION@/${VERSION}/g" \
    -e "s/@ARCH@/${ARCH}/g" \
    -e "s/@INSTALLED_SIZE@/${INSTALLED_SIZE}/g" \
    "${REPO}/contrib/debian/control.in" > "${STAGE}/DEBIAN/control"
chmod 644 "${STAGE}/DEBIAN/control"
install -Dm755 "${REPO}/contrib/debian/postinst" "${STAGE}/DEBIAN/postinst"
install -Dm755 "${REPO}/contrib/debian/prerm" "${STAGE}/DEBIAN/prerm"
cat > "${STAGE}/DEBIAN/conffiles" <<'CONF'
/etc/pipewire/pipewire.conf.d/50-krdp-audio-relay.conf
/etc/xdg/autostart/krdp-audio-relay-send-gui.desktop
/etc/xdg/autostart/krdp-audio-relay-recv-gui.desktop
CONF
chmod 644 "${STAGE}/DEBIAN/conffiles"

mkdir -p "${OUT_DIR}"
rm -f "${OUT}"

if command -v dpkg-deb >/dev/null 2>&1; then
    echo "[deb] packaging with dpkg-deb..."
    dpkg-deb --root-owner-group --build "${STAGE}" "${OUT}" >/dev/null
else
    echo "[deb] dpkg-deb not found; packaging with tar + python3 fallback..."
    printf '2.0\n' > "${TMP_PKG}/debian-binary"
    tar --owner=0 --group=0 --numeric-owner -czf "${TMP_PKG}/control.tar.gz" -C "${STAGE}/DEBIAN" .
    tar --owner=0 --group=0 --numeric-owner --exclude=./DEBIAN -cJf "${TMP_PKG}/data.tar.xz" -C "${STAGE}" .
    python3 - "${TMP_PKG}" "${OUT}" <<'PY'
import os
import sys
import time

tmp, out = sys.argv[1], sys.argv[2]
members = [
    ("debian-binary", open(os.path.join(tmp, "debian-binary"), "rb").read()),
    ("control.tar.gz", open(os.path.join(tmp, "control.tar.gz"), "rb").read()),
    ("data.tar.xz", open(os.path.join(tmp, "data.tar.xz"), "rb").read()),
]
with open(out, "wb") as f:
    f.write(b"!<arch>\n")
    now = int(time.time())
    for name, data in members:
        header = (
            f"{name:<16}{now:<12}{0:<6}{0:<6}{'100644':<8}{len(data):<10}`\n"
        ).encode()
        f.write(header)
        f.write(data)
        if len(data) % 2:
            f.write(b"\n")
PY
fi

echo "[deb] built ${OUT}"
echo "[deb] install with: sudo apt install ${OUT}   (or: sudo dpkg -i ${OUT})"
