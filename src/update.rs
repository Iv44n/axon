use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

pub const SITE: &str = "https://iv44n.github.io/axon";
const LATEST: &str = "https://github.com/Iv44n/axon/releases/latest";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

const PS_MODULES: &str = "PSModulePath";

#[cfg(not(windows))]
pub const INSTALLER: &str = "install.sh";
#[cfg(windows)]
pub const INSTALLER: &str = "install.ps1";

pub fn private_dir(base: &Path) -> std::io::Result<PathBuf> {
    let b = crate::os::fs::private_dirs();
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos());
    for n in 0..100u32 {
        let dir = base.join(format!("axon-upgrade-{}-{:08x}", std::process::id(), nanos.wrapping_add(n.wrapping_mul(0x9e37_79b9))));
        match b.create(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::ErrorKind::AlreadyExists.into())
}

pub fn parse(v: &str) -> Option<(u32, u32, u32)> {
    let mut n = v.strip_prefix('v').unwrap_or(v).split('.').map(|p| p.parse::<u32>().ok());
    let t = (n.next()??, n.next()??, n.next()??);
    n.next().is_none().then_some(t)
}

pub fn prefix_of(exe: &Path) -> Option<PathBuf> {
    let dir = exe.parent()?;
    #[cfg(not(windows))]
    {
        let prefix = dir.parent()?;
        (dir.file_name()? == "bin" && prefix.join("share/doc/axon/config.example").is_file()).then(|| prefix.to_path_buf())
    }
    #[cfg(windows)]
    {
        dir.join("install.ps1").is_file().then(|| strip_verbatim(dir))
    }
}

#[cfg(windows)]
fn strip_verbatim(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    match s.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC\\") => PathBuf::from(rest),
        _ => p.to_path_buf(),
    }
}

pub fn latest() -> Option<String> {
    let null = if cfg!(windows) { "NUL" } else { "/dev/null" };
    let out = Command::new("curl").args(["-fsSLI", "--max-time", "20", "-o", null, "-w", "%{url_effective}", LATEST]).stderr(Stdio::null()).output().ok()?;
    let url = String::from_utf8(out.stdout).ok()?;
    let tag = url.trim().rsplit_once("/tag/")?.1;
    (out.status.success() && parse(tag).is_some()).then(|| tag.to_string())
}

pub fn fetch(url: &str, to: &Path) -> bool {
    let to = to.to_string_lossy();
    let tries: &[(&str, &[&str])] = if cfg!(windows) {
        &[("curl", &["-fsSL", "--retry", "3", "-o", &to, url]), ("powershell", &["-NoProfile", "-Command", &format!("$ProgressPreference='SilentlyContinue'; Invoke-WebRequest -UseBasicParsing -Uri '{url}' -OutFile '{to}'")])]
    } else {
        &[("curl", &["-fsSL", "--retry", "3", "-o", &to, url]), ("wget", &["-q", "--tries=3", "-O", &to, url])]
    };
    for (program, args) in tries {
        match Command::new(program).args(*args).env_remove(PS_MODULES).status() {
            Ok(s) => return s.success(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => return false,
        }
    }
    false
}

pub fn installer(script: &Path, prefix: &Path, version: Option<&str>) -> Command {
    #[cfg(not(windows))]
    let mut c = {
        let mut c = Command::new("sh");
        c.arg(script).arg("--prefix").arg(prefix);
        if let Some(v) = version {
            c.args(["--version", v]);
        }
        c
    };
    #[cfg(windows)]
    let mut c = {
        let mut c = Command::new("powershell");
        c.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]).arg(script).arg("-Prefix").arg(prefix);
        if let Some(v) = version {
            c.args(["-Version", v]);
        }
        c
    };
    c.env_remove("AXON_PREFIX").env_remove("AXON_VERSION").env_remove(PS_MODULES);
    c
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    Installed(String),
    Available(String),
}

const FIRST_CHECK: std::time::Duration = std::time::Duration::from_secs(30);
const EVERY: std::time::Duration = std::time::Duration::from_secs(6 * 3600);

pub fn spawn_checker(found: std::sync::Arc<std::sync::Mutex<Option<Found>>>, notify: impl Fn() + Send + 'static) {
    let _ = std::thread::Builder::new().name("update".into()).spawn(move || {
        let mut told = None;
        std::thread::sleep(FIRST_CHECK);
        loop {
            if let Some(f) = check(&mut told) {
                *found.lock().expect("the update lock is never poisoned: panic=abort") = Some(f);
                notify();
            }
            std::thread::sleep(EVERY);
        }
    });
}

fn check(told: &mut Option<String>) -> Option<Found> {
    if std::env::var_os("AXON_RELEASES").is_some() {
        return None;
    }
    let exe = std::env::current_exe().and_then(|p| p.canonicalize()).ok()?;
    let prefix = prefix_of(&exe)?;
    let tag = latest()?;
    if parse(&tag) <= parse(VERSION) || told.as_deref() == Some(&tag) {
        return None;
    }
    if !writable(&prefix) {
        *told = Some(tag.clone());
        return Some(Found::Available(tag));
    }
    let site = std::env::var("AXON_SITE").unwrap_or_else(|_| SITE.into());
    let url = format!("{}/{INSTALLER}", site.trim_end_matches('/'));
    let dir = private_dir(&std::env::temp_dir()).ok()?;
    let script = dir.join(INSTALLER);
    let ok = fetch(&url, &script) && {
        let mut c = installer(&script, &prefix, Some(&tag));
        c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
        c.status().is_ok_and(|s| s.success())
    };
    let _ = std::fs::remove_dir_all(&dir);
    ok.then(|| {
        *told = Some(tag.clone());
        Found::Installed(tag)
    })
}

fn writable(prefix: &Path) -> bool {
    let dir = if cfg!(windows) { prefix.to_path_buf() } else { prefix.join("bin") };
    let probe = dir.join(format!(".axon-update-probe-{}", std::process::id()));
    let made = std::fs::OpenOptions::new().write(true).create_new(true).open(&probe).is_ok();
    let _ = std::fs::remove_file(&probe);
    made
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_as_numbers() {
        assert_eq!(parse("v0.3.0"), Some((0, 3, 0)));
        assert_eq!(parse("0.10.2"), Some((0, 10, 2)));
        assert!(parse("v0.10.0") > parse("v0.9.9"));
        for bad in ["", "v", "0.3", "0.3.0.1", "0.4.0-dev", "latest", "vx.y.z"] {
            assert_eq!(parse(bad), None, "{bad:?}");
        }
        assert!(parse("nonsense") <= parse(VERSION));
    }

    #[test]
    fn the_installer_goes_in_a_new_folder_of_its_own() {
        let base = std::env::temp_dir().join(format!("axon-upgrade-base-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let a = private_dir(&base).unwrap();
        let b = private_dir(&base).unwrap();
        assert_ne!(a, b, "a folder that is there already is never taken");
        assert!(a.starts_with(&base) && a.is_dir() && std::fs::read_dir(&a).unwrap().next().is_none());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&a).unwrap().permissions().mode() & 0o777, 0o700);
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn an_installed_axon_is_known_by_what_the_installer_left() {
        let dir = std::env::temp_dir().join(format!("axon-upgrade-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        #[cfg(not(windows))]
        let (exe, mark) = (dir.join("bin/axon"), dir.join("share/doc/axon/config.example"));
        #[cfg(windows)]
        let (exe, mark) = (dir.join("axon.exe"), dir.join("install.ps1"));
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, "").unwrap();
        assert_eq!(prefix_of(&exe), None, "a binary alone is a build, not an install");
        std::fs::create_dir_all(mark.parent().unwrap()).unwrap();
        std::fs::write(&mark, "").unwrap();
        assert_eq!(prefix_of(&exe).as_deref(), Some(dir.as_path()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_folder_is_writable_when_a_file_can_be_made_in_it() {
        let base = std::env::temp_dir().join(format!("axon-writable-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("bin")).unwrap();
        assert!(writable(&base));
        assert!(std::fs::read_dir(base.join("bin")).unwrap().next().is_none(), "the probe is removed");
        assert!(!writable(&base.join("missing")));
        let _ = std::fs::remove_dir_all(&base);
    }
}
