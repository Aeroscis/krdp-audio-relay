# Repository Guidelines

- **Release page / release notes order**: GitHub Release descriptions and the matching
  `CHANGELOG.md` version sections are written **Chinese first, then English**
  (中文在前，English 在后). Keep both languages in that order.
- **Release notes source**: release notes come from the matching version section of the
  root `CHANGELOG.md` (Keep a Changelog format); do not add per-version release-note files.
- **Windows release artifacts**: every Windows release ships both a portable zip
  (`krdp-audio-relay_<version>_windows-x64.zip`) and an Inno Setup installer
  (`krdp-audio-relay_<version>_windows-x64_setup.exe`, script in `contrib/windows/installer.iss`).
- **Bilingual docs**: root `README.md` is Chinese, `docs/README.en.md` is English; keep both in
  sync and preserve the language switcher line at the top.
- **Branches**: development goes to `develop`; `main` only receives merges/tags/releases.
  Release flow: verify on `develop` → merge to `main` → tag `vX.Y.Z` on `main` → push `main`
  and the tag.

- **Do not push every small change**: make and test edits locally, batch them, and wait
  for the user's explicit go-ahead before committing and pushing to the remote (or tagging
  a release). Pushing on every individual fix is not wanted.
