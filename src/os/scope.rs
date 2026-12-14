use std::{
    ffi::OsStr,
    path::Path,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

const PROBE_WAIT: Duration = Duration::from_secs(2);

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

fn possible(booted: &Path, runtime: Option<&OsStr>, path: Option<&OsStr>) -> bool {
    let Some(run) = runtime.map(Path::new) else { return false };
    booted.is_dir()
        && (run.join("systemd/private").exists() || run.join("bus").exists())
        && path.is_some_and(|p| std::env::split_paths(p).any(|dir| dir.join("systemd-run").is_file()))
}

pub struct Probe(Option<Child>);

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
    pub fn works(mut self) -> bool {
        self.0.take().is_some_and(|child| ended_well(child, PROBE_WAIT))
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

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
        assert_ne!(args("sh", 1, 0), args("sh", 1, 1));
        assert_ne!(args("sh", 1, 0), args("sh", 2, 0));
    }

    #[test]
    fn a_dollar_in_the_shells_path_survives_systemd_runs_escaping() {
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

        assert!(!ok(&booted, Some(run.as_os_str()), Some(&path)));
        std::fs::write(run.join("bus"), "").unwrap();
        assert!(ok(&booted, Some(run.as_os_str()), Some(&path)));
        std::fs::remove_file(run.join("bus")).unwrap();
        std::fs::create_dir_all(run.join("systemd")).unwrap();
        std::fs::write(run.join("systemd/private"), "").unwrap();
        assert!(ok(&booted, Some(run.as_os_str()), Some(&path)));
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
