# Repository Guidelines

- **Release page / release notes order**: GitHub Release descriptions and the matching
  `CHANGELOG.md` version sections are written **Chinese first, then English**
  (中文在前，English 在后). Keep both languages in that order.
- **Release notes source**: release notes come from the matching version section of the
  root `CHANGELOG.md` (Keep a Changelog format); do not add per-version release-note files.
- **Packaging lives in the repo**: packaging/build/install scripts must be checked in
  instead of run as one-off commands: `contrib/build-deb.sh` + `contrib/debian/`
  (Linux `.deb`), `contrib/arch/` (Arch PKGBUILD), `contrib/install-linux.sh`
  (per-user Linux installer), `contrib/build-windows.bat` + `contrib/windows/installer.iss`.
- **Linux release artifacts**: every release ships
  `krdp-audio-relay_<version>_amd64.deb` (built by `contrib/build-deb.sh`; contains the
  four `/usr/bin` binaries, systemd user unit, PipeWire drop-in, desktop/autostart
  entries, icons, docs and licenses). Arch users install the same release through
  `contrib/arch/PKGBUILD`.
- **Arch Linux package**: `contrib/arch/PKGBUILD` repackages the GitHub Release `.deb`
  as `krdp-audio-relay-bin` (x86_64; `-bin` is the Arch convention for binary
  repackages; `provides`/`conflicts` `krdp-audio-relay`), with Arch dependency names,
  licenses/docs under `krdp-audio-relay-bin`, and `krdp-audio-relay-bin.install`
  running `systemctl --global enable/disable krdp-audio-relayd.service`. After each
  release `vX.Y.Z`, update `pkgver=X.Y.Z`, `pkgrel=1` and `sha256sums` (sha256 of the
  published `.deb`) in `contrib/arch/PKGBUILD` and verify `makepkg -f`; bump `pkgrel`
  when only the Arch packaging changes for the same upstream version.
- **Version bump**: bump the version in all Cargo manifests (core, CLI, `ui-send`,
  `ui-recv`) and add the matching `CHANGELOG.md` section before tagging.
- **Windows release artifacts**: every Windows release ships both a portable zip
  (`krdp-audio-relay_<version>_windows-x64.zip`) and an Inno Setup installer
  (`krdp-audio-relay_<version>_windows-x64_setup.exe`, script in `contrib/windows/installer.iss`).
- **Bilingual docs**: root `README.md` is Chinese, `docs/README.en.md` is English; the
  user/development guides (`docs/user-guide*.md`, `docs/development*.md`) are bilingual
  too. Keep both languages in sync and preserve the language switcher line at the top.
- **Branches**: development goes to `develop`; `main` only receives merges/tags/releases.
  Release flow: verify on `develop` → merge to `main` → tag `vX.Y.Z` on `main` → push `main`
  and the tag → after the tag CI publishes the Release, update `contrib/arch/PKGBUILD`
  for the new version on `develop` and merge `main` back into `develop`.

- **Do not push every small change**: make and test edits locally, batch them, and wait
  for the user's explicit go-ahead before committing and pushing to the remote (or tagging
  a release). Pushing on every individual fix is not wanted.
