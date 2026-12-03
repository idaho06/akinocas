//! Child-process worker: the spike binary re-executed with `--worker`, JSON lines over stdin/stdout,
//! optionally under a memory cap: `prlimit --as=<bytes>` (address space) on Linux, a Job Object
//! (committed memory) on Windows.

use crate::proto::{Req, Resp, exec};
use std::io::{BufRead, BufReader, Write};
#[cfg(unix)]
use std::os::unix::process::ExitStatusExt;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

/// Entry point of the child: a reader thread feeds requests and exits the process on EOF (so the
/// child dies when the parent dies); the main thread runs jobs one by one.
pub fn worker_main() -> ! {
    let (tx, rx) = mpsc::channel::<Result<Req, String>>();
    let stack_mb: usize = std::env::var("S2_STACK_MB")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(8);
    thread::spawn(move || {
        let stdin = std::io::stdin();
        for line in stdin.lock().lines() {
            let Ok(line) = line else { break };
            let msg = serde_json::from_str::<Req>(&line).map_err(|e| format!("bad request: {e}"));
            if tx.send(msg).is_err() {
                break;
            }
        }
        std::process::exit(0);
    });
    let stdout = std::io::stdout();
    for msg in rx {
        let resp = match msg {
            Ok(req) => {
                // each job on its own thread with a configurable stack; a panic becomes an error
                let r2 = req.clone();
                let job = thread::Builder::new()
                    .stack_size(stack_mb << 20)
                    .spawn(move || exec(&r2))
                    .map_err(|e| e.to_string())
                    .and_then(|h| h.join().map_err(|p| panic_text(&p)));
                job.unwrap_or_else(|e| error_resp(req.id, e))
            }
            Err(e) => error_resp(0, e),
        };
        let mut out = stdout.lock();
        let _ = writeln!(out, "{}", serde_json::to_string(&resp).unwrap_or_default());
        let _ = out.flush();
    }
    std::process::exit(0)
}

fn panic_text(p: &Box<dyn std::any::Any + Send>) -> String {
    let s = p
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_default();
    format!("panic: {s}")
}

fn error_resp(id: u64, e: String) -> Resp {
    Resp {
        id,
        ok: false,
        out: e.clone(),
        out_len: e.len(),
        json_bytes: 0,
        ser_ms: 0.0,
        convert_ms: 0.0,
        op_ms: 0.0,
    }
}

#[derive(Debug)]
pub enum Outcome {
    Ok(Resp),
    Timeout,
    Cancelled,
    Crashed(String),
}

pub struct Worker {
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<Option<String>>,
    next_id: u64,
    pub pid: u32,
    /// Windows: Job Object carrying the memory cap; closed after the child is reaped.
    #[cfg(windows)]
    job: Option<windows_sys::Win32::Foundation::HANDLE>,
}

/// How long after a deadline/cancel the requester got control back, and how long kill+reap took.
#[derive(Debug, Default, Clone, Copy)]
pub struct Stop {
    pub late_ms: f64,
    pub kill_ms: f64,
    /// Peak resident memory of the child seen while waiting (MiB), and wall time of the request.
    pub peak_rss_mib: f64,
    pub wall_ms: f64,
}

impl Worker {
    pub fn spawn(mem_limit: Option<u64>) -> std::io::Result<Self> {
        Self::spawn_with(mem_limit, None)
    }

    /// Spawn the worker. `mem_limit` (bytes) caps the child's memory: on Linux via
    /// `prlimit --as` (address space) as a wrapper process, on Windows by assigning the child
    /// to a Job Object with `JOB_OBJECT_LIMIT_PROCESS_MEMORY` (committed memory).
    pub fn spawn_with(mem_limit: Option<u64>, stack_mb: Option<usize>) -> std::io::Result<Self> {
        let exe = std::env::current_exe()?;
        #[cfg(target_os = "linux")]
        let mut cmd = match mem_limit {
            Some(bytes) => {
                let mut c = Command::new("prlimit");
                c.arg(format!("--as={bytes}")).arg("--").arg(&exe);
                c
            }
            None => Command::new(&exe),
        };
        #[cfg(windows)]
        let mut cmd = Command::new(&exe); // the memory cap is a Job Object, not a wrapper
        if let Some(mb) = stack_mb {
            cmd.env("S2_STACK_MB", mb.to_string());
        }
        let mut child = cmd
            .arg("--worker")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| std::io::Error::other("no stdin"))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| std::io::Error::other("no stdout"))?;
        let (tx, lines) = mpsc::channel();
        // separate reader thread: a big response can never deadlock the pipe
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                match line {
                    Ok(l) => {
                        if tx.send(Some(l)).is_err() {
                            return;
                        }
                    }
                    Err(_) => break,
                }
            }
            let _ = tx.send(None); // EOF: the child is gone
        });
        let pid = child.id();
        #[cfg(windows)]
        let job = match mem_limit {
            Some(bytes) => match job_with_memory_cap(&child, bytes) {
                Ok(j) => Some(j),
                Err(e) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(e);
                }
            },
            None => None,
        };
        Ok(Worker {
            child,
            stdin,
            lines,
            next_id: 1,
            pid,
            #[cfg(windows)]
            job,
        })
    }

    /// Send a request and wait until it finishes, the deadline passes or `cancel` fires.
    /// On timeout/cancel the child is killed (the worker must then be replaced).
    pub fn run(
        &mut self,
        mut req: Req,
        deadline: Duration,
        cancel: Option<&Receiver<()>>,
    ) -> (Outcome, Stop) {
        req.id = self.next_id;
        self.next_id += 1;
        let line = serde_json::to_string(&req).unwrap_or_default();
        if writeln!(self.stdin, "{line}")
            .and_then(|_| self.stdin.flush())
            .is_err()
        {
            return (Outcome::Crashed(self.status()), Stop::default());
        }
        let start = Instant::now();
        let slice = Duration::from_millis(5);
        let mut peak = 0.0f64;
        let mut last_sample = Instant::now() - Duration::from_secs(1);
        loop {
            if last_sample.elapsed() >= Duration::from_millis(50) {
                peak = peak.max(crate::procinfo::rss_mib(self.pid).unwrap_or(0.0));
                last_sample = Instant::now();
            }
            let fill = |mut s: Stop| {
                s.peak_rss_mib = peak;
                s.wall_ms = ms(start);
                s
            };
            if let Some(c) = cancel
                && c.try_recv().is_ok()
            {
                let t = Instant::now();
                let kill_ms = self.kill();
                return (
                    Outcome::Cancelled,
                    fill(Stop {
                        late_ms: ms(t),
                        kill_ms,
                        ..Stop::default()
                    }),
                );
            }
            let left = deadline.saturating_sub(start.elapsed());
            if left.is_zero() {
                let late = (start.elapsed() - deadline).as_secs_f64() * 1000.0;
                let kill_ms = self.kill();
                return (
                    Outcome::Timeout,
                    fill(Stop {
                        late_ms: late,
                        kill_ms,
                        ..Stop::default()
                    }),
                );
            }
            match self.lines.recv_timeout(left.min(slice)) {
                Ok(Some(l)) => {
                    return match serde_json::from_str::<Resp>(&l) {
                        Ok(r) if r.id == req.id || r.id == 0 => {
                            (Outcome::Ok(r), fill(Stop::default()))
                        }
                        Ok(_) => continue,
                        Err(e) => (
                            Outcome::Crashed(format!("bad response: {e}")),
                            Stop::default(),
                        ),
                    };
                }
                Ok(None) | Err(RecvTimeoutError::Disconnected) => {
                    let st = self.status();
                    return (Outcome::Crashed(st), fill(Stop::default()));
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
    }

    /// Kill and reap; returns milliseconds taken.
    pub fn kill(&mut self) -> f64 {
        let t = Instant::now();
        let _ = self.child.kill();
        let _ = self.child.wait();
        ms(t)
    }

    #[cfg(unix)]
    fn status(&mut self) -> String {
        match self.child.wait() {
            Ok(s) => match (s.code(), s.signal()) {
                (Some(c), _) => format!("exit code {c}"),
                (None, Some(sig)) => format!("signal {sig}{}", signal_name(sig)),
                _ => format!("{s}"),
            },
            Err(e) => format!("wait error {e}"),
        }
    }

    #[cfg(windows)]
    fn status(&mut self) -> String {
        match self.child.wait() {
            // crashes surface as NTSTATUS exit codes (e.g. 0xC0000409 on stack overflow)
            Ok(s) => match s.code() {
                Some(c) => format!("exit code {c:#010X}"),
                None => format!("{s}"),
            },
            Err(e) => format!("wait error {e}"),
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        #[cfg(windows)]
        if let Some(job) = self.job.take() {
            // SAFETY: job is a valid Job Object handle owned by this Worker (closed exactly once);
            // the child is already reaped, and KILL_ON_JOB_CLOSE covers any survivor.
            unsafe { windows_sys::Win32::Foundation::CloseHandle(job) };
        }
    }
}

#[cfg(unix)]
fn signal_name(sig: i32) -> &'static str {
    match sig {
        6 => " (SIGABRT)",
        9 => " (SIGKILL)",
        11 => " (SIGSEGV)",
        _ => "",
    }
}

/// Windows memory cap: create a Job Object limited to `bytes` of process memory (killed when the
/// job handle closes) and assign `child` to it. The child may run a few instructions before the
/// assignment lands — accepted race. Returns the job handle to keep open for the child's lifetime.
#[cfg(windows)]
fn job_with_memory_cap(
    child: &Child,
    bytes: u64,
) -> std::io::Result<windows_sys::Win32::Foundation::HANDLE> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOB_OBJECT_LIMIT_PROCESS_MEMORY, JOBOBJECT_BASIC_LIMIT_INFORMATION,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject,
    };

    fn close(job: HANDLE) -> std::io::Error {
        // SAFETY: job is a valid job handle, closed exactly once on this failure path.
        unsafe { CloseHandle(job) };
        std::io::Error::last_os_error()
    }

    // SAFETY: null attributes and null name create an unnamed job object; no preconditions.
    let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
    if job.is_null() {
        return Err(std::io::Error::last_os_error());
    }
    let info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION {
        BasicLimitInformation: JOBOBJECT_BASIC_LIMIT_INFORMATION {
            LimitFlags: JOB_OBJECT_LIMIT_PROCESS_MEMORY | JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
            ..Default::default()
        },
        ProcessMemoryLimit: bytes as usize,
        ..Default::default()
    };
    // SAFETY: job is a valid job handle; info is a valid extended-limit struct of the given size.
    let set = unsafe {
        SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            &info as *const _ as *const core::ffi::c_void,
            std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        )
    };
    if set == 0 {
        return Err(close(job));
    }
    // SAFETY: child.as_raw_handle() is the child's process handle, valid while `child` is alive;
    // job is a valid job handle.
    let assigned = unsafe { AssignProcessToJobObject(job, child.as_raw_handle() as HANDLE) };
    if assigned == 0 {
        return Err(close(job));
    }
    Ok(job)
}

pub fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}
