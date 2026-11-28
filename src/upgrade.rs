//! `axon upgrade` (ADR 0047): puts the latest release where this axon is installed. It asks GitHub which release is the
//! latest and, when that is newer than this one, runs the installer the website serves (`install.sh` on Linux,
//! `install.ps1` on Windows: `scripts/get.sh`, `scripts/get.ps1`) for the prefix this binary sits in. Downloading,
//! checking and installing are that installer's, so the command is the README's one-liner without the typing; nothing
//! of it is in the binary but this.
//!
//! `AXON_SITE` replaces the website (where the installer comes from) and `AXON_RELEASES`, which the installer reads,
//! replaces the releases: a mirror, or `file://` folders for a test.
use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const SITE: &str = "https://iv44n.github.io/axon";
const LATEST: &str = "https://github.com/Iv44n/axon/releases/latest";
const VERSION: &str = env!("CARGO_PKG_VERSION");

const USAGE: &str = "usage: axon upgrade [VERSION]

Installs the latest release (or VERSION, such as v0.3.0) over this axon, where it is installed, with the installer
of https://iv44n.github.io/axon. Open windows keep the version they started with until axon is started again.";

/// The installer's name on the website, and how it is run with the prefix and the release.
#[cfg(not(windows))]
const INSTALLER: &str = "install.sh";
#[cfg(windows)]
const INSTALLER: &str = "install.ps1";

pub fn run(args: &[String]) -> i32 {
    let wanted = match args {
        [] => None,
        [a] if a == "-h" || a == "--help" => {
            println!("{USAGE}");
            return 0;
        }
        [v] if parse(v).is_some() => Some(if v.starts_with('v') { v.clone() } else { format!("v{v}") }),
        _ => {
            eprintln!("{USAGE}");
            return 2;
        }
    };
    let exe = match std::env::current_exe().and_then(|p| p.canonicalize()) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("axon: cannot tell where this axon is: {e}");
            return 1;
        }
    };
    let Some(prefix) = prefix_of(&exe) else {
        eprintln!(
            "axon: {} was not put there by the installer, so there is nothing to upgrade in place.\n\
             A build from source updates with `git pull` and `scripts/install.sh`; a release installs with the line on {SITE}",
            exe.display()
        );
        return 1;
    };

    // The release to install: the one asked for, or the latest when it is newer than this one. A mirror
    // (`AXON_RELEASES`) has no "latest" to ask about, nor has a machine without curl: the installer takes its latest.
    let target = match wanted {
        Some(v) => Some(v),
        None if std::env::var_os("AXON_RELEASES").is_some() => None,
        None => match latest() {
            Some(tag) if parse(&tag) <= parse(VERSION) => {
                println!("axon {VERSION} is up to date (the latest release is {tag})");
                return 0;
            }
            tag => tag,
        },
    };
    match &target {
        Some(v) => println!("axon: {VERSION} -> {v}, in {}", prefix.display()),
        None => println!("axon: {VERSION} -> the latest release, in {}", prefix.display()),
    }

    let site = std::env::var("AXON_SITE").unwrap_or_else(|_| SITE.into());
    let url = format!("{}/{INSTALLER}", site.trim_end_matches('/'));
    let script = std::env::temp_dir().join(format!("axon-upgrade-{}-{INSTALLER}", std::process::id()));
    if !fetch(&url, &script) {
        eprintln!("axon: could not download the installer ({url})");
        let _ = std::fs::remove_file(&script);
        return 1;
    }
    let status = installer(&script, &prefix, target.as_deref()).status();
    let _ = std::fs::remove_file(&script);
    match status {
        Ok(s) if s.success() => {
            println!("axon: upgraded; start axon again to run the new version");
            0
        }
        Ok(s) => {
            eprintln!("axon: the installer failed (what it said is above)");
            s.code().unwrap_or(1)
        }
        Err(e) => {
            eprintln!("axon: cannot run the installer: {e}");
            1
        }
    }
}

/// `v0.3.0`, `0.3.0` -> `(0, 3, 0)`; anything else (`0.4.0-dev` too) is none.
fn parse(v: &str) -> Option<(u32, u32, u32)> {
    let mut n = v.strip_prefix('v').unwrap_or(v).split('.').map(|p| p.parse::<u32>().ok());
    let t = (n.next()??, n.next()??, n.next()??);
    n.next().is_none().then_some(t)
}

/// The prefix an installer put `exe` in, recognised by what that installer leaves beside it: `<prefix>/bin/axon` with
/// `<prefix>/share/doc/axon/config.example` (`scripts/install.sh`), or `<prefix>\axon.exe` with `<prefix>\install.ps1`
/// (`scripts/install.ps1`, which keeps itself there as the uninstaller).
fn prefix_of(exe: &Path) -> Option<PathBuf> {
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

/// `canonicalize` gives `\\?\C:\...` on Windows, which PowerShell's paths do not take.
#[cfg(windows)]
fn strip_verbatim(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    match s.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC\\") => PathBuf::from(rest),
        _ => p.to_path_buf(),
    }
}

/// The tag of the latest release, from where GitHub's "latest" link leads (`.../releases/tag/v0.3.0`): curl follows it
/// and says where it ended. None without curl or a network.
fn latest() -> Option<String> {
    let null = if cfg!(windows) { "NUL" } else { "/dev/null" };
    let out = Command::new("curl").args(["-fsSLI", "--max-time", "20", "-o", null, "-w", "%{url_effective}", LATEST]).stderr(Stdio::null()).output().ok()?;
    let url = String::from_utf8(out.stdout).ok()?;
    let tag = url.trim().rsplit_once("/tag/")?.1;
    (out.status.success() && parse(tag).is_some()).then(|| tag.to_string())
}

/// Downloads `url` (`https://` or `file://`) to `to` with the first downloader there is.
fn fetch(url: &str, to: &Path) -> bool {
    let to = to.to_string_lossy();
    let tries: &[(&str, &[&str])] = if cfg!(windows) {
        // curl comes with Windows 10 1803 and later; PowerShell's own download before that.
        &[("curl", &["-fsSL", "--retry", "3", "-o", &to, url]), ("powershell", &["-NoProfile", "-Command", &format!("$ProgressPreference='SilentlyContinue'; Invoke-WebRequest -UseBasicParsing -Uri '{url}' -OutFile '{to}'")])]
    } else {
        &[("curl", &["-fsSL", "--retry", "3", "-o", &to, url]), ("wget", &["-q", "--tries=3", "-O", &to, url])]
    };
    for (program, args) in tries {
        match Command::new(program).args(*args).status() {
            Ok(s) => return s.success(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => return false,
        }
    }
    false
}

/// The installer run for `prefix`, at `version` or the latest.
fn installer(script: &Path, prefix: &Path, version: Option<&str>) -> Command {
    #[cfg(not(windows))]
    let mut c = {
        let mut c = Command::new("sh");
        c.arg(script).arg("--prefix").arg(prefix);
        if let Some(v) = version {
            c.args(["--version", v]);
        }
        c
    };
    // Windows PowerShell is always there; a downloaded script runs only with the policy off for it.
    #[cfg(windows)]
    let mut c = {
        let mut c = Command::new("powershell");
        c.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]).arg(script).arg("-Prefix").arg(prefix);
        if let Some(v) = version {
            c.args(["-Version", v]);
        }
        c
    };
    // The installer reads these too: the prefix and release are said here, not left to what the environment says.
    c.env_remove("AXON_PREFIX").env_remove("AXON_VERSION");
    c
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
        // A release that cannot be read is never "newer" than this one: `None` sorts first.
        assert!(parse("nonsense") <= parse(VERSION));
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
}
