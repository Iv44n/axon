use std::path::PathBuf;

/// The directory process `pid` is in: the kernel's `/proc/<pid>/cwd` on Linux, the process's own block on Windows (cmd
/// and most programs; PowerShell's `cd` does not move it, so its hook says where it is, see `history::Hook::Dir`).
pub fn cwd(pid: u32) -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    return std::fs::read_link(format!("/proc/{pid}/cwd")).ok();
    #[cfg(windows)]
    return super::windows::process_cwd(pid);
}

/// Whether process `pid` still runs (a report file of one that does not is stale).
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

pub fn user_name() -> String {
    ["USER", "LOGNAME", "USERNAME"].iter().find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty())).unwrap_or_default()
}

pub fn host_name() -> String {
    #[cfg(target_os = "linux")]
    return std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
    #[cfg(windows)]
    return std::env::var("COMPUTERNAME").unwrap_or_default();
}

/// The CPU time this process has used, in milliseconds.
pub fn cpu_ms() -> u64 {
    #[cfg(windows)]
    return super::windows::cpu_ms();
    // `utime` and `stime` of /proc/self/stat (fields 14 and 15, after the command in parentheses), in clock ticks of 10 ms.
    #[cfg(not(windows))]
    return std::fs::read_to_string("/proc/self/stat")
        .ok()
        .and_then(|s| {
            let f: Vec<&str> = s.rsplit_once(')')?.1.split_whitespace().collect();
            Some((f.get(11)?.parse::<u64>().ok()? + f.get(12)?.parse::<u64>().ok()?) * 10)
        })
        .unwrap_or(0);
}

/// The memory this process holds in RAM, in kilobytes.
pub fn resident_kb() -> u64 {
    #[cfg(windows)]
    return super::windows::resident_kb();
    #[cfg(not(windows))]
    return std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| s.lines().find_map(|l| l.strip_prefix("VmRSS:")?.trim().strip_suffix("kB")?.trim().parse().ok()))
        .unwrap_or(0);
}
