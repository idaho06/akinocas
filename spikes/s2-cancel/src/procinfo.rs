//! Process readings: CPU time, resident memory and thread count of a process.
//! Linux reads /proc; Windows uses the Win32 API (windows-sys). Both return None when the
//! process is gone (callers rely on that as an "exited" check).

#[cfg(target_os = "linux")]
mod linux {
    /// (utime + stime) in seconds, or None if the process is gone.
    pub fn cpu_secs(pid: u32) -> Option<f64> {
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        // fields after the ")" of the command name
        let rest = &stat[stat.rfind(')')? + 2..];
        let f: Vec<&str> = rest.split_whitespace().collect();
        let utime: f64 = f.get(11)?.parse().ok()?;
        let stime: f64 = f.get(12)?.parse().ok()?;
        Some((utime + stime) / 100.0)
    }

    /// Resident set size in MiB.
    pub fn rss_mib(pid: u32) -> Option<f64> {
        let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
        let line = status.lines().find(|l| l.starts_with("VmRSS:"))?;
        let kb: f64 = line.split_whitespace().nth(1)?.parse().ok()?;
        Some(kb / 1024.0)
    }

    /// Number of threads of a process.
    pub fn threads(pid: u32) -> Option<usize> {
        let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
        status
            .lines()
            .find(|l| l.starts_with("Threads:"))?
            .split_whitespace()
            .nth(1)?
            .parse()
            .ok()
    }
}

#[cfg(target_os = "linux")]
pub use linux::{cpu_secs, rss_mib, threads};

#[cfg(windows)]
mod win {
    use windows_sys::Win32::Foundation::{
        CloseHandle, FILETIME, HANDLE, INVALID_HANDLE_VALUE, STILL_ACTIVE,
    };
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
    };
    use windows_sys::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
        PROCESS_VM_READ,
    };

    /// Open `pid` for query (and VM-read) access; None if it cannot be opened.
    /// The caller must `CloseHandle` the result.
    fn open(pid: u32) -> Option<HANDLE> {
        // SAFETY: OpenProcess has no preconditions; the result is null-checked below and
        // every returned handle is closed exactly once by the caller.
        let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ, 0, pid) };
        if h.is_null() || h == INVALID_HANDLE_VALUE {
            return None;
        }
        Some(h)
    }

    /// True if the process behind `h` has exited. A process handle can outlive the process
    /// (while anyone holds it open), so the exit-code check is required.
    fn exited(h: HANDLE) -> bool {
        let mut code = 0u32;
        // SAFETY: h is a valid process handle from open(); code is a valid out-pointer.
        let ok = unsafe { GetExitCodeProcess(h, &mut code) };
        ok == 0 || code != STILL_ACTIVE as u32
    }

    fn filetime_secs(f: &FILETIME) -> f64 {
        let v = (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime);
        v as f64 * 1e-7 // 100 ns units
    }

    fn cpu_secs_of(h: HANDLE) -> Option<f64> {
        if exited(h) {
            return None;
        }
        let mut creation = FILETIME::default();
        let mut exit = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        // SAFETY: h is a valid handle with PROCESS_QUERY_LIMITED_INFORMATION; all four
        // pointers are valid out-structs.
        let ok = unsafe { GetProcessTimes(h, &mut creation, &mut exit, &mut kernel, &mut user) };
        if ok == 0 {
            return None;
        }
        Some(filetime_secs(&kernel) + filetime_secs(&user))
    }

    fn rss_mib_of(h: HANDLE) -> Option<f64> {
        if exited(h) {
            return None;
        }
        let mut pmc = PROCESS_MEMORY_COUNTERS {
            cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
            ..Default::default()
        };
        // SAFETY: h is a valid handle with PROCESS_VM_READ; pmc is a valid out-struct with cb set.
        let ok = unsafe { K32GetProcessMemoryInfo(h, &mut pmc, pmc.cb) };
        if ok == 0 {
            return None;
        }
        Some(pmc.WorkingSetSize as f64 / (1 << 20) as f64)
    }

    /// (kernel + user) CPU time in seconds, or None if the process is gone.
    pub fn cpu_secs(pid: u32) -> Option<f64> {
        let h = open(pid)?;
        let r = cpu_secs_of(h);
        // SAFETY: h came from open() and is closed exactly once here.
        unsafe { CloseHandle(h) };
        r
    }

    /// Working set (resident memory) in MiB, or None if the process is gone.
    pub fn rss_mib(pid: u32) -> Option<f64> {
        let h = open(pid)?;
        let r = rss_mib_of(h);
        // SAFETY: h came from open() and is closed exactly once here.
        unsafe { CloseHandle(h) };
        r
    }

    /// Number of threads of a process.
    pub fn threads(pid: u32) -> Option<usize> {
        // SAFETY: TH32CS_SNAPTHREAD with th32ProcessID 0 snapshots all threads system-wide;
        // the returned snapshot handle is closed exactly once below.
        let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
        if snap.is_null() || snap == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut count = 0usize;
        let mut entry = THREADENTRY32 {
            dwSize: std::mem::size_of::<THREADENTRY32>() as u32,
            ..Default::default()
        };
        // SAFETY: snap is a valid snapshot handle; entry is a valid THREADENTRY32 with dwSize set.
        let mut ok = unsafe { Thread32First(snap, &mut entry) };
        while ok != 0 {
            if entry.th32OwnerProcessID == pid {
                count += 1;
            }
            // SAFETY: snap is a valid snapshot handle; entry is still valid.
            ok = unsafe { Thread32Next(snap, &mut entry) };
        }
        // SAFETY: snap is a valid snapshot handle, closed exactly once here.
        unsafe { CloseHandle(snap) };
        Some(count)
    }
}

#[cfg(windows)]
pub use win::{cpu_secs, rss_mib, threads};
