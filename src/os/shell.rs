pub fn path() -> String {
    #[cfg(unix)]
    return std::env::var("SHELL").unwrap_or_default();
    #[cfg(windows)]
    return windows();
}

#[cfg(windows)]
fn windows() -> String {
    let on_path = |name: &str| std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|d| d.join(name)).find(|f| f.is_file()));
    let env_dir = |k: &str, rest: &str| std::env::var_os(k).map(|d| std::path::Path::new(&d).join(rest));
    if let Some(s) = std::env::var("AXON_SHELL").ok().filter(|s| !s.is_empty()) {
        return s;
    }
    let found = on_path("pwsh.exe")
        .or_else(|| env_dir("ProgramFiles", "PowerShell\\7\\pwsh.exe").filter(|f| f.is_file()))
        .or_else(|| on_path("powershell.exe"))
        .or_else(|| env_dir("SystemRoot", "System32\\WindowsPowerShell\\v1.0\\powershell.exe").filter(|f| f.is_file()));
    found.map(|f| f.to_string_lossy().into_owned()).or_else(|| std::env::var("COMSPEC").ok()).unwrap_or_else(|| "powershell.exe".into())
}
