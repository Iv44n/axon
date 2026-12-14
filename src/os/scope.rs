use std::{
    ffi::OsStr,
    path::Path,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

/// How long `Probe::works` waits for `systemd-run`: a user manager that does not answer must not hold the
/// first window back for the bus's own timeout (25 s).
const PROBE_WAIT: Duration = Duration::from_secs(2);

/// What `systemd-run` is given to start `shell` in a scope of its own (`[windows] scope`, ADR 0038): a transient
/// unit in `app.slice`, named as the freedesktop convention names an application's (`app-axon-<axon's pid>w<window>`),
/// so the system monitor and `systemd-cgtop` list it as what it is. `--scope` puts the process in the scope and then
/// `exec`s the command in that same process, so the shell keeps the pid axon reads `/proc` by. `--quiet` keeps the
/// "Running scope as unit" notice off the terminal, `--collect` lets the unit go even when it ends in failure.
/// systemd-run reads `$$` as an escaped `$`, so the program's own `$` are doubled.
pub fn args(shell: &str, axon: u32, window: u64) -> Vec<String> {
    vec![
        "--user".into(),
        "--scope".into(),
        "--collect".into(),
        "--quiet".into(),
        "--slice=app.slice".into(),
        format!("--unit=app-axon-{axon}w{window}.scope"),
        format!("--description=axon window {window}"),
        "--".into(),
        shell.replace('$', "$$"),
    ]
}

/// Whether this machine can give a shell a scope: systemd is the init system (`booted` is its `/run/systemd/system`),
/// its user manager listens (a private socket or the user bus under `runtime`) and `systemd-run` is on the `path`.
fn possible(booted: &Path, runtime: Option<&OsStr>, path: Option<&OsStr>) -> bool {
    let Some(run) = runtime.map(Path::new) else { return false };
    booted.is_dir()
        && (run.join("systemd/private").exists() || run.join("bus").exists())
        && path.is_some_and(|p| std::env::split_paths(p).any(|dir| dir.join("systemd-run").is_file()))
}

/// A try of the scope, started early (`probe`) so it runs while the window is being made, and awaited
/// (`works`) just before the first shell: a `systemd-run` that fails would leave a window with no shell, and the
/// last window closing quits axon, so a machine where it fails must be known before the first one.
pub struct Probe(Option<Child>);

/// Starts the probe when `wanted` and the machine could (`possible`): `systemd-run` running `true` in a scope.
pub fn probe(wanted: bool) -> Probe {
    let possible = wanted
        && possible(
            Path::new("/run/systemd/system"),
            std::env::var_os("XDG_RUNTIME_DIR").as_deref(),
            std::env::var_os("PATH").as_deref(),
        );
    let child = possible
        .then(|| {
            Command::new("systemd-run")
                .args(["--user", "--scope", "--collect", "--quiet", "--slice=app.slice", "--", "true"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .ok()
        })
        .flatten();
    Probe(child)
}

impl Probe {
    /// Whether a shell can have its scope here: the probe ended well. One that was not wanted, could not start or
    /// takes longer than `PROBE_WAIT` (it is killed) says no.
    pub fn works(mut self) -> bool {
        self.0.take().is_some_and(|child| ended_well(child, PROBE_WAIT))
    }
}

impl Drop for Probe {
    /// A probe nobody waited for (the window could not be made after all) does not outlive its use or stay a zombie.
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// Whether `child` exits with success within `limit`; one still running then is killed and reaped.
fn ended_well(mut child: Child, limit: Duration) -> bool {
    let end = Instant::now() + limit;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(1)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scope_is_a_transient_unit_named_after_the_app_with_the_shell_last() {
        let a = args("/bin/zsh", 4242, 3);
        for want in ["--user", "--scope", "--quiet", "--collect", "--slice=app.slice", "--unit=app-axon-4242w3.scope"] {
            assert!(a.iter().any(|x| x == want), "{want} is missing from {a:?}");
        }
        assert_eq!(a[a.len() - 2..], ["--", "/bin/zsh"], "the shell comes after `--`, alone: no arguments, as the PTY layer starts it");
        assert!(a.iter().any(|x| x == "--description=axon window 3"));
        // Two windows of one axon, and two axons, never share a unit name.
        assert_ne!(args("sh", 1, 0), args("sh", 1, 1));
        assert_ne!(args("sh", 1, 0), args("sh", 2, 0));
    }

    #[test]
    fn a_dollar_in_the_shells_path_survives_systemd_runs_escaping() {
        // systemd-run turns `$$` into `$` even for a scope (measured), so `/opt/a$b/sh` has to go as `$$`.
        assert_eq!(args("/opt/a$b/sh", 1, 0).last().unwrap(), "/opt/a$$b/sh");
        assert_eq!(args("/bin/bash", 1, 0).last().unwrap(), "/bin/bash");
    }

    #[test]
    fn a_scope_needs_systemd_its_user_manager_and_systemd_run() {
        let root = std::env::temp_dir().join(format!("axon-scope-{}", std::process::id()));
        let (booted, run, bin, other) = (root.join("booted"), root.join("run"), root.join("bin"), root.join("other"));
        for dir in [&booted, &run, &bin, &other] {
            std::fs::create_dir_all(dir).unwrap();
        }
        std::fs::write(bin.join("systemd-run"), "").unwrap();
        let path = std::env::join_paths([&other, &bin]).unwrap();
        let ok = |booted: &Path, runtime: Option<&OsStr>, path: Option<&OsStr>| possible(booted, runtime, path);

        // No user manager yet: neither its private socket nor the bus.
        assert!(!ok(&booted, Some(run.as_os_str()), Some(&path)));
        // The bus alone is enough (`systemd-run --user` falls back to it), and so is the private socket.
        std::fs::write(run.join("bus"), "").unwrap();
        assert!(ok(&booted, Some(run.as_os_str()), Some(&path)));
        std::fs::remove_file(run.join("bus")).unwrap();
        std::fs::create_dir_all(run.join("systemd")).unwrap();
        std::fs::write(run.join("systemd/private"), "").unwrap();
        assert!(ok(&booted, Some(run.as_os_str()), Some(&path)));
        // Each missing piece says no: not booted with systemd, no runtime dir, no systemd-run on the PATH.
        assert!(!ok(&root.join("nothing"), Some(run.as_os_str()), Some(&path)));
        assert!(!ok(&booted, None, Some(&path)));
        assert!(!ok(&booted, Some(run.as_os_str()), Some(other.as_os_str())));
        assert!(!ok(&booted, Some(run.as_os_str()), None));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_probe_that_was_not_wanted_says_no_without_starting_anything() {
        assert!(probe(false).0.is_none());
        assert!(!probe(false).works());
    }

    #[test]
    fn a_probe_counts_only_a_clean_exit_and_never_waits_past_its_limit() {
        let run = |prog: &str, arg: &str| Command::new(prog).arg(arg).stdin(Stdio::null()).spawn().unwrap();
        assert!(ended_well(run("true", ""), Duration::from_secs(5)));
        assert!(!ended_well(run("false", ""), Duration::from_secs(5)));
        let start = Instant::now();
        assert!(!ended_well(run("sleep", "30"), Duration::from_millis(50)), "a hang is a no");
        assert!(start.elapsed() < Duration::from_secs(5), "and it is killed, not waited for");
    }
}
