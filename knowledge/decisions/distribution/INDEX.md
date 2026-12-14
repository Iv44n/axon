# Decisions: distribution

How axon reaches users: release bundles, the installers and the website. Never edited: superseded by a new ADR.

- [0035 · Release bundles, web installer, site](0035-release-bundles-web-installer-site.md) — tags build glibc 2.35 bundles; `curl | sh` checks SHA-256; one static page on Pages.
- [0040 · Windows bundle, installer, site picker](0040-windows-bundle-installer-site.md) — a zip behind the self-test; `irm | iex` installs per user.
- [0047 · `axon upgrade` runs the site's installer](0047-axon-upgrade-runs-the-site-installer.md) — in place, for its own prefix; Windows moves the running exe aside.
- [0051 · axon updates itself in the background](0051-axon-updates-itself-in-the-background.md) — checks every 6 h, installs where it can write, toasts; `[update] auto`.
