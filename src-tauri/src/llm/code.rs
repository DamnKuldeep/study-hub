//! Running a short JavaScript program for the agent: arithmetic, tables of numbers, simulations, checks.
//! The window runs it in a sandbox with no network, no files and a time limit (`features/ask/runner.ts`), and
//! hands back what it printed.

use crate::commands::ai::Ai;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

/// Longest a program may run, as seen from here. The sandbox's own limit is shorter.
const WAIT: Duration = Duration::from_secs(15);
/// Longest program accepted.
pub const MAX_CODE: usize = 4_000;

#[derive(Clone, Serialize)]
struct Job {
    id: String,
    code: String,
}

#[derive(Debug, Deserialize, PartialEq)]
pub struct Outcome {
    pub ok: bool,
    #[serde(default)]
    pub out: String,
    #[serde(default)]
    pub error: Option<String>,
}

/// What the sandbox sent back, tolerating a reply that is not what was expected.
pub fn parse_outcome(data: &str) -> Outcome {
    serde_json::from_str(data).unwrap_or_else(|_| Outcome { ok: false, out: String::new(), error: Some(data.chars().take(200).collect()) })
}

/// Run the code in the window's sandbox and wait for what it printed.
pub async fn run(app: &AppHandle, code: &str) -> Outcome {
    let id = format!("code-{}", studyhub_core::util::new_id());
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.state::<Ai>().renders.lock().unwrap().insert(id.clone(), tx);
    let _ = app.emit("run-code", Job { id: id.clone(), code: code.chars().take(MAX_CODE).collect() });
    match tokio::time::timeout(WAIT, rx).await {
        Ok(Ok(data)) => parse_outcome(&data),
        _ => {
            app.state::<Ai>().renders.lock().unwrap().remove(&id);
            Outcome { ok: false, out: String::new(), error: Some("The code could not be run. Keep the app window open and try again.".into()) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sandbox_reply_is_read_and_a_bad_reply_is_an_error() {
        assert_eq!(parse_outcome(r#"{"ok":true,"out":"42"}"#), Outcome { ok: true, out: "42".into(), error: None });
        let e = parse_outcome(r#"{"ok":false,"error":"ReferenceError: x is not defined"}"#);
        assert!(!e.ok && e.error.as_deref() == Some("ReferenceError: x is not defined"));
        let bad = parse_outcome("not json at all");
        assert!(!bad.ok && bad.error.as_deref() == Some("not json at all"));
    }
}
