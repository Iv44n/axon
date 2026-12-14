---
type: decision
status: accepted
updated: 2026-12-03
related: [0047-axon-upgrade-runs-the-site-installer.md, 0035-release-bundles-web-installer-site.md]
---
# 0051 · axon looks for a release in the background and installs it, as Zed does

**Decision:** `[update] auto` (on by default) starts a thread (`upgrade::spawn_checker`) that waits 30 s after axon starts and then
checks every 6 h. A check is `axon upgrade`'s (0047): the latest release is where GitHub's `releases/latest` leads, compared with
`CARGO_PKG_VERSION`. When it is newer and the prefix axon is installed in (found as 0047 finds it) is one the user can write in
(a probe file in `bin/`), it downloads the website's installer and runs it for that prefix with its output nowhere (no terminal,
no `sudo` prompt; on Windows `CREATE_NO_WINDOW`), then the UI thread shows a toast, "axon X.Y.Z is installed · restart axon to
update". Where the prefix is not writable (a system prefix) nothing is installed and the toast says a release is out and to
run `axon upgrade`. A release is told once per run (`told`); a failed install is tried again at the next check. Open windows keep the
version they started with, as after `axon upgrade`; the new binary is what starts next (Linux replaces the file by rename).
Nothing runs for a build from source (no prefix), with `AXON_RELEASES` set (a mirror has no "latest"), or in a run with a
debugging aid (`keep::aids`, the self-test). `[update] auto = false` turns it off.

**Why:** the user asked for what Zed does: the app stays current without being told. The installer already does the download, the
SHA-256 check and the install, tested end to end (0047), so the thread only decides *when*; no download code, no HTTP or TLS
dependency in the binary. The thread sleeps between checks (idle stays at 0 % CPU: nothing to wake the loop but a finding).

**Supersedes** the line in 0047's "Rejected" about updating in the background; the command is unchanged.

**Privacy:** the one request that leaves is the `releases/latest` page (what `axon upgrade` already asks), every 6 h; the installer
fetches the bundle only when there is a newer one. `auto = false` stops all of it.

**Rejected:** an in-app "Restart now" button (killing the shells of the open windows is not ours to do; the session file brings
the windows back, but the toast leaves the choice); installing into a system prefix with `sudo` from a thread (no terminal to ask);
a check at start with no delay (it competes with the first shell); a daemon or a timer unit (an axon that is not running has no
use for a new version).

**Revisit if:** users want a title-bar badge or a restart button that keeps the session; releases move off GitHub; a package manager
owns the install (it should be left alone, as 0047 says).
