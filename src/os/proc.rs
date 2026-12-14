use std::path::PathBuf;

pub fn cwd(pid: u32) -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    return std::fs::read_link(format!("/proc/{pid}/cwd")).ok();
    #[cfg(windows)]
    return super::windows::process_cwd(pid);
}

pub fn alive(pid: u32) -> bool {
    #[cfg(target_os = "linux")]
    return std::path::Path::new(&format!("/proc/{pid}")).exists();
    #[cfg(windows)]
    return super::windows::process_alive(pid);
}

pub fn same_program(pid: u32) -> bool {
    #[cfg(target_os = "linux")]
    {
        let comm = |p: &str| std::fs::read_to_string(format!("/proc/{p}/comm")).ok();
        comm(&pid.to_string()).is_some_and(|c| Some(c) == comm("self"))
    }
    #[cfg(windows)]
    {
        let _ = pid;
        true
    }
}

pub fn terminal_of(pid: u32) -> Option<Vec<u8>> {
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::ffi::OsStrExt;
        std::fs::read_link(format!("/proc/{pid}/fd/0")).ok().map(|t| t.as_os_str().as_bytes().to_vec())
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = pid;
        None
    }
}

pub fn user_name() -> String {
    ["USER", "LOGNAME", "USERNAME"].iter().find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty())).unwrap_or_default()
}

pub fn host_name() -> String {
    #[cfg(target_os = "linux")]
    return std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
    #[cfg(windows)]
    return std::env::var("COMPUTERNAME").unwrap_or_default();
}

pub fn cpu_ms() -> u64 {
    #[cfg(windows)]
    return super::windows::cpu_ms();
    #[cfg(not(windows))]
    return std::fs::read_to_string("/proc/self/stat")
        .ok()
        .and_then(|s| {
            let f: Vec<&str> = s.rsplit_once(')')?.1.split_whitespace().collect();
            Some((f.get(11)?.parse::<u64>().ok()? + f.get(12)?.parse::<u64>().ok()?) * 10)
        })
        .unwrap_or(0);
}

pub fn resident_kb() -> u64 {
    #[cfg(windows)]
    return super::windows::resident_kb();
    #[cfg(not(windows))]
    return std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| s.lines().find_map(|l| l.strip_prefix("VmRSS:")?.trim().strip_suffix("kB")?.trim().parse().ok()))
        .unwrap_or(0);
}
