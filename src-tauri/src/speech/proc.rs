//! Running a helper program: read its output line by line, stop it on request, and keep the last words of its complaints.

use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use studyhub_core::{Error, Result};
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::Command;

fn pump(stream: impl AsyncRead + Unpin + Send + 'static, tx: tokio::sync::mpsc::UnboundedSender<String>) {
    tokio::spawn(async move {
        let mut lines = BufReader::new(stream).lines();
        while let Ok(Some(l)) = lines.next_line().await {
            if tx.send(l).is_err() {
                break;
            }
        }
    });
}

/// Run `cmd` to the end. `on_line` sees each line of output. Ok(()) only if the program succeeded;
/// otherwise the error carries the last lines it printed, so the cause can be shown.
pub async fn run(mut cmd: Command, cancel: &AtomicBool, mut on_line: impl FnMut(&str)) -> Result<()> {
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // no console window
    let mut child = cmd.spawn().map_err(|e| Error::Invalid(format!("Couldn't start a helper program: {e}")))?;
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    pump(child.stdout.take().expect("piped"), tx.clone());
    pump(child.stderr.take().expect("piped"), tx);
    let mut tail: Vec<String> = Vec::new();
    loop {
        tokio::select! {
            line = rx.recv() => match line {
                Some(l) => {
                    on_line(&l);
                    let l = l.trim().to_string();
                    if !l.is_empty() && !l.contains("progress =") && !l.starts_with("[download]") {
                        tail.push(l);
                        if tail.len() > 8 { tail.remove(0); }
                    }
                }
                None => break,
            },
            _ = tokio::time::sleep(Duration::from_millis(250)) => {
                if cancel.load(Ordering::Relaxed) {
                    child.kill().await.ok();
                    return Err(Error::Invalid("Cancelled.".into()));
                }
            }
        }
    }
    let status = child.wait().await.map_err(|e| Error::Invalid(e.to_string()))?;
    if status.success() {
        return Ok(());
    }
    let why = tail.join(" · ");
    let why: String = why.chars().rev().take(500).collect::<Vec<_>>().into_iter().rev().collect();
    Err(Error::Invalid(if why.is_empty() { "A helper program stopped without saying why.".into() } else { why }))
}
