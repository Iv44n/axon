use std::path::PathBuf;

/// The user's home directory: `$HOME`, or on Windows `%USERPROFILE%`.
pub fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).filter(|h| !h.is_empty()).map(PathBuf::from)
}

pub fn config_home() -> Option<PathBuf> {
    match std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
        Some(d) => Some(PathBuf::from(d)),
        // `~/.config` on Linux; `%APPDATA%` (`C:\Users\me\AppData\Roaming`) on Windows.
        #[cfg(target_os = "linux")]
        None => Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")),
        #[cfg(windows)]
        None => std::env::var_os("APPDATA").filter(|v| !v.is_empty()).map(PathBuf::from).or_else(|| home().map(|h| h.join("AppData").join("Roaming"))),
    }
}

/// A file of axon's in the state directory: `$XDG_STATE_HOME/axon/<name>` (`~/.local/state/axon/<name>`), or
/// `%LOCALAPPDATA%\axon\<name>` on Windows. None where there is no home.
pub fn state_file(name: &str) -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    let base = std::env::var_os("XDG_STATE_HOME").filter(|v| !v.is_empty()).map(PathBuf::from).or_else(|| home().map(|h| h.join(".local").join("state")))?;
    #[cfg(windows)]
    let base = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()).map(PathBuf::from).or_else(|| home().map(|h| h.join("AppData").join("Local")))?;
    Some(base.join("axon").join(name))
}

pub fn runtime_dir() -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    return std::env::var_os("XDG_RUNTIME_DIR").filter(|d| !d.is_empty()).map(PathBuf::from);
    #[cfg(windows)]
    return Some(std::env::temp_dir());
}

/// Windows paths do not tell upper from lower case.
pub fn same_name(a: &str, b: &str) -> bool {
    if cfg!(windows) { a.eq_ignore_ascii_case(b) } else { a == b }
}
