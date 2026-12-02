//! Child-process worker: the spike binary re-executed with `--worker`, JSON lines over stdin/stdout,
//! optionally under `prlimit --as=<bytes>` (address-space cap).

use crate::proto::{Req, Resp, exec};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::process::ExitStatusExt;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

/// Entry point of the child: a reader thread feeds requests and exits the process on EOF (so the
/// child dies when the parent dies); the main thread runs jobs one by one.
pub fn worker_main() -> ! {
    let (tx, rx) = mpsc::channel::<Req>();
    thread::spawn(move || {
        let stdin = std::io::stdin();
        for line in stdin.lock().lines() {
            let Ok(line) = line else { break };
            match serde_json::from_str::<Req>(&line) {
                Ok(req) => {
                    if tx.send(req).is_err() {
                        break;
                    }
                }
                Err(e) => eprintln!("worker: bad request: {e}"),
            }
        }
        std::process::exit(0);
    });
    let stdout = std::io::stdout();
    for req in rx {
        let resp = exec(&req);
        let mut out = stdout.lock();
        let _ = writeln!(out, "{}", serde_json::to_string(&resp).unwrap_or_default());
        let _ = out.flush();
    }
    std::process::exit(0)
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
}

/// How long after a deadline/cancel the requester got control back, and how long kill+reap took.
#[derive(Debug, Default, Clone, Copy)]
pub struct Stop {
    pub late_ms: f64,
    pub kill_ms: f64,
}

impl Worker {
    pub fn spawn(mem_limit: Option<u64>) -> std::io::Result<Self> {
        let exe = std::env::current_exe()?;
        let mut cmd = match mem_limit {
            Some(bytes) => {
                let mut c = Command::new("prlimit");
                c.arg(format!("--as={bytes}")).arg("--").arg(&exe);
                c
            }
            None => Command::new(&exe),
        };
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
        Ok(Worker {
            child,
            stdin,
            lines,
            next_id: 1,
            pid,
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
        loop {
            if let Some(c) = cancel
                && c.try_recv().is_ok()
            {
                let t = Instant::now();
                let kill_ms = self.kill();
                return (
                    Outcome::Cancelled,
                    Stop {
                        late_ms: ms(t),
                        kill_ms,
                    },
                );
            }
            let left = deadline.saturating_sub(start.elapsed());
            if left.is_zero() {
                let late = (start.elapsed() - deadline).as_secs_f64() * 1000.0;
                let kill_ms = self.kill();
                return (
                    Outcome::Timeout,
                    Stop {
                        late_ms: late,
                        kill_ms,
                    },
                );
            }
            match self.lines.recv_timeout(left.min(slice)) {
                Ok(Some(l)) => {
                    return match serde_json::from_str::<Resp>(&l) {
                        Ok(r) if r.id == req.id => (Outcome::Ok(r), Stop::default()),
                        Ok(_) => continue,
                        Err(e) => (
                            Outcome::Crashed(format!("bad response: {e}")),
                            Stop::default(),
                        ),
                    };
                }
                Ok(None) | Err(RecvTimeoutError::Disconnected) => {
                    return (Outcome::Crashed(self.status()), Stop::default());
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
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn signal_name(sig: i32) -> &'static str {
    match sig {
        6 => " (SIGABRT)",
        9 => " (SIGKILL)",
        11 => " (SIGSEGV)",
        _ => "",
    }
}

pub fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}
