#![allow(unsafe_code)]
use std::{
    ffi::c_void,
    mem::{size_of, zeroed},
    path::PathBuf,
    ptr::{null, null_mut},
};

use windows_sys::{
    Wdk::System::Threading::{NtQueryInformationProcess, ProcessBasicInformation},
    Win32::{
        Foundation::*,
        Storage::FileSystem::{CreateFileW, FILE_SHARE_WRITE, OPEN_EXISTING},
        System::{
            Console::{ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_ERROR_HANDLE, STD_OUTPUT_HANDLE, SetStdHandle},
            Diagnostics::Debug::ReadProcessMemory,
            ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
            Threading::{GetCurrentProcess, GetExitCodeProcess, GetProcessTimes, OpenProcess, PROCESS_BASIC_INFORMATION, PROCESS_QUERY_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ},
        },
    },
};

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// The local hour and minute, as the system's time zone says (the clock chip, `context.rs`).
pub fn local_hm() -> (u32, u32) {
    let mut t = SYSTEMTIME { wYear: 0, wMonth: 0, wDayOfWeek: 0, wDay: 0, wHour: 0, wMinute: 0, wSecond: 0, wMilliseconds: 0 };
    // SAFETY: `t` is a valid SYSTEMTIME for the call to fill.
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
    ((t.wHour as u32).min(23), (t.wMinute as u32).min(59))
}

// ------------------------------------------------------------- processes --

/// The directory process `pid` is in, read from its own block: the pid's PEB holds a pointer to its parameters, which
/// hold the current directory. What a program that does not change it (PowerShell's `cd` does not) never moves.
pub fn process_cwd(pid: u32) -> Option<PathBuf> {
    // SAFETY: reads another process's memory at the addresses its PEB gives, into buffers of the sizes asked for; every
    // read is checked. Offsets are those of a 64-bit process (`PEB.ProcessParameters` at 0x20,
    // `RTL_USER_PROCESS_PARAMETERS.CurrentDirectory.DosPath` at 0x38: Length, MaximumLength, Buffer at +8).
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, 0, pid);
        if h.is_null() {
            return None;
        }
        let r = (|| {
            let mut pbi: PROCESS_BASIC_INFORMATION = zeroed();
            let mut ret = 0u32;
            let status = NtQueryInformationProcess(h, ProcessBasicInformation, &mut pbi as *mut _ as *mut c_void, size_of::<PROCESS_BASIC_INFORMATION>() as u32, &mut ret);
            if status != 0 || pbi.PebBaseAddress.is_null() {
                return None;
            }
            let read = |addr: usize, buf: &mut [u8]| ReadProcessMemory(h, addr as *const c_void, buf.as_mut_ptr() as *mut c_void, buf.len(), null_mut()) != 0;
            let mut ptr = [0u8; 8];
            if !read(pbi.PebBaseAddress as usize + 0x20, &mut ptr) {
                return None;
            }
            let params = usize::from_ne_bytes(ptr);
            let mut us = [0u8; 16];
            if params == 0 || !read(params + 0x38, &mut us) {
                return None;
            }
            let len = u16::from_ne_bytes([us[0], us[1]]) as usize;
            let buf = usize::from_ne_bytes(us[8..16].try_into().ok()?);
            if buf == 0 || len == 0 || len > 32768 {
                return None;
            }
            let mut raw = vec![0u8; len];
            if !read(buf, &mut raw) {
                return None;
            }
            let units: Vec<u16> = raw.chunks_exact(2).map(|c| u16::from_ne_bytes([c[0], c[1]])).collect();
            let mut s = String::from_utf16_lossy(&units);
            // "C:\Users\me\" -> "C:\Users\me", but "C:\" stays.
            if s.len() > 3 && s.ends_with('\\') {
                s.pop();
            }
            Some(PathBuf::from(s))
        })();
        CloseHandle(h);
        r
    }
}

/// Whether process `pid` still runs.
pub fn process_alive(pid: u32) -> bool {
    // SAFETY: opens a handle with the least access that can ask, and closes it.
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return false;
        }
        let mut code = 0u32;
        let ok = GetExitCodeProcess(h, &mut code) != 0 && code == STILL_ACTIVE as u32;
        CloseHandle(h);
        ok
    }
}

/// The CPU time this process has used so far (kernel and user), in milliseconds: the self-test's idle check.
pub fn cpu_ms() -> u64 {
    // SAFETY: the pseudo-handle of this process and four FILETIMEs to fill.
    unsafe {
        let (mut created, mut exited, mut kernel, mut user): (FILETIME, FILETIME, FILETIME, FILETIME) = zeroed();
        if GetProcessTimes(GetCurrentProcess(), &mut created, &mut exited, &mut kernel, &mut user) == 0 {
            return 0;
        }
        let t = |f: FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) / 10_000; // 100 ns units
        t(kernel) + t(user)
    }
}

/// The memory this process holds in RAM (its working set), in kilobytes: the Windows counterpart of the resident set.
pub fn resident_kb() -> u64 {
    // SAFETY: a counters struct of the size it says, filled for this process.
    unsafe {
        let mut c: PROCESS_MEMORY_COUNTERS = zeroed();
        c.cb = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        if K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) == 0 {
            return 0;
        }
        c.WorkingSetSize as u64 / 1024
    }
}

/// The user's locale as `es-ES`: what the language of the interface follows (no `LANG` on Windows).
pub fn locale_name() -> Option<String> {
    use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;
    let mut buf = [0u16; 85];
    // SAFETY: `buf` is the 85 units (LOCALE_NAME_MAX_LENGTH) the call may write, NUL included.
    let n = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
    (n > 1).then(|| String::from_utf16_lossy(&buf[..n as usize - 1]))
}

/// A window program has no console of its own: `axon --version` and `axon config show`, typed in one, print to the
/// console that started them (where the standard handles are not set yet).
pub fn attach_console() {
    if std::env::args_os().nth(1).is_none() {
        return; // no command: the window opens, there is nothing to print
    }
    // SAFETY: attaches to the parent's console and points the standard handles that are not set at it.
    unsafe {
        if AttachConsole(ATTACH_PARENT_PROCESS) == 0 {
            return;
        }
        for which in [STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
            let h = GetStdHandle(which);
            if h.is_null() || h == INVALID_HANDLE_VALUE {
                let con = CreateFileW(wide("CONOUT$").as_ptr(), GENERIC_READ | GENERIC_WRITE, FILE_SHARE_WRITE, null(), OPEN_EXISTING, 0, null_mut());
                if con != INVALID_HANDLE_VALUE {
                    SetStdHandle(which, con);
                }
            }
        }
    }
}
