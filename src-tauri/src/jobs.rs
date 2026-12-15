//! Run commands one after another, streaming output to the UI as events.

use std::collections::HashMap;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::Notify;

use crate::models::Cmd;

#[derive(Default)]
pub struct Jobs {
    next: AtomicU64,
    cancel: Mutex<HashMap<u64, Arc<Notify>>>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Output {
    job_id: u64,
    text: String,
    stream: &'static str,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Done {
    job_id: u64,
    ok: bool,
    cancelled: bool,
    elapsed_ms: u64,
}

impl Jobs {
    pub fn start(self: &Arc<Self>, app: AppHandle, commands: Vec<Cmd>) -> u64 {
        let id = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        let cancel = Arc::new(Notify::new());
        self.cancel.lock().unwrap().insert(id, cancel.clone());
        let jobs = self.clone();
        tauri::async_runtime::spawn(async move {
            let started = Instant::now();
            let (ok, cancelled) = run_all(&app, id, commands, cancel).await;
            jobs.cancel.lock().unwrap().remove(&id);
            let _ = app.emit(
                "job-done",
                Done { job_id: id, ok, cancelled, elapsed_ms: started.elapsed().as_millis() as u64 },
            );
        });
        id
    }

    pub fn cancel(&self, id: u64) {
        if let Some(n) = self.cancel.lock().unwrap().get(&id) {
            n.notify_one();
        }
    }
}

fn emit(app: &AppHandle, job_id: u64, stream: &'static str, text: impl Into<String>) {
    let _ = app.emit("job-output", Output { job_id, text: text.into(), stream });
}

async fn pump(app: AppHandle, job_id: u64, stream: &'static str, mut pipe: impl AsyncRead + Unpin) {
    let mut buf = vec![0u8; 8192];
    while let Ok(n) = pipe.read(&mut buf).await {
        if n == 0 {
            break;
        }
        emit(&app, job_id, stream, String::from_utf8_lossy(&buf[..n]));
    }
}

/// Returns (ok, cancelled). Stops at the first failing command.
async fn run_all(app: &AppHandle, id: u64, commands: Vec<Cmd>, cancel: Arc<Notify>) -> (bool, bool) {
    for c in commands {
        emit(app, id, "cmd", format!("$ {c}\n"));
        let Some((program, args)) = c.argv.split_first() else { continue };
        let mut command = tokio::process::Command::new(program);
        command.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
        #[cfg(windows)]
        command.creation_flags(0x0800_0000);
        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(e) => {
                emit(app, id, "error", format!("Could not start {program}: {e}\n"));
                return (false, false);
            }
        };
        let out = tauri::async_runtime::spawn(pump(app.clone(), id, "stdout", child.stdout.take().unwrap()));
        let err = tauri::async_runtime::spawn(pump(app.clone(), id, "stderr", child.stderr.take().unwrap()));
        let status = tokio::select! {
            status = child.wait() => status,
            () = cancel.notified() => {
                let _ = child.kill().await;
                let _ = out.await;
                let _ = err.await;
                emit(app, id, "error", "Cancelled.\n");
                return (false, true);
            }
        };
        let _ = out.await;
        let _ = err.await;
        match status {
            Ok(s) if s.success() => {}
            Ok(s) => {
                emit(app, id, "error", format!("Exited with code {}\n", s.code().unwrap_or(-1)));
                return (false, false);
            }
            Err(e) => {
                emit(app, id, "error", format!("{e}\n"));
                return (false, false);
            }
        }
    }
    (true, false)
}
