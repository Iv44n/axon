use crate::update::{INSTALLER, SITE, VERSION, fetch, installer, latest, parse, prefix_of, private_dir};

const USAGE: &str = "usage: axon upgrade [VERSION]

Installs the latest release (or VERSION, such as v0.3.0) over this axon, where it is installed, with the installer
of https://iv44n.github.io/axon. Open windows keep the version they started with until axon is started again.";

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
    let dir = match private_dir(&std::env::temp_dir()) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("axon: cannot make a folder for the installer in {}: {e}", std::env::temp_dir().display());
            return 1;
        }
    };
    let script = dir.join(INSTALLER);
    if !fetch(&url, &script) {
        eprintln!("axon: could not download the installer ({url})");
        let _ = std::fs::remove_dir_all(&dir);
        return 1;
    }
    let status = installer(&script, &prefix, target.as_deref()).status();
    let _ = std::fs::remove_dir_all(&dir);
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
