---
type: decision
status: accepted
updated: 2026-11-28
related: [0035-release-bundles-web-installer-site.md, 0040-windows-bundle-installer-site.md]
---
# 0047 · `axon upgrade` runs the website's installer for the prefix it is installed in

**Decision:** `axon upgrade [VERSION]` (`src/upgrade.rs`) updates an installed axon in place. It finds the prefix from its own
path and what the installer leaves there (`<prefix>/bin/axon` + `share/doc/axon/config.example`; `<prefix>\axon.exe` +
`install.ps1`), and refuses anything else (a build in `target/`, a copied binary). With no version it asks GitHub which release is
the latest (curl follows `releases/latest` to `.../tag/vX.Y.Z`) and stops when that is not newer than itself. Otherwise it downloads
the installer the website serves (`install.sh` = `scripts/get.sh`, `install.ps1` = `scripts/get.ps1`) into a new folder only it can write to (0700, never one already there: another user could change the script before it runs) and runs it with
the prefix and the version, so downloading, the SHA-256 check, sudo for a system prefix and the install stay the installers'.
`AXON_SITE` replaces the website as `AXON_RELEASES` replaces the releases (a mirror, `file://` for tests). On Windows a running
axon holds its exe, and `axon upgrade` runs from it: `install.ps1` now moves the exe in use aside (`axon.exe.<id>.old`, which Windows
allows) and copies the new one in its place; the old ones go at the next install or the uninstall. Open windows keep running the
version they started with until axon is started again.

**Why:** updating was "run the install line again", which nobody remembers; `axon upgrade` is what a user types. The installers
already do everything right, are tested end to end (CI), and change with the site; the command carries only the prefix and the
version (one small module, no download code, no HTTP or TLS dependency in the binary). The latest-release check uses the redirect,
not the API (no rate limit, no JSON), as 0035's asset URLs do.

**Rejected:** embedding `get.sh`/`get.ps1` in the binary (an old binary would run an old installer, and it costs size); an HTTP
client in axon (a dependency for one command); updating in the background or at start (network at start, a binary changing under a
running app); a self-replacing exe on Windows without the installer (the shortcut, PATH and Apps entry would not follow).

**Revisit if:** releases move off GitHub or the site; a package manager (winget, a distro) installs axon (it should refuse and
name that manager); Windows' "PowerShell does not wait for a window program" makes the output unreadable (a console `axon-cli.exe`).
