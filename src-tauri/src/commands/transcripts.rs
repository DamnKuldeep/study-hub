//! Transcripts and the tools that make them.

use crate::commands::ai::Ai;
use crate::speech::tools::ToolState;
use crate::speech::{job, Speech};
use crate::state::AppState;
use serde::Serialize;
use studyhub_core::knowledge::Scope;
use studyhub_core::library::transcripts::{MediaStatus, Transcript};
use studyhub_core::Result;
use tauri::{AppHandle, Emitter, State};

#[derive(Clone, Serialize)]
struct Progress {
    what: String,
    done: u64,
    total: u64,
}

#[tauri::command]
pub fn tools_status(speech: State<'_, Speech>) -> Vec<ToolState> {
    speech.tools.state()
}

/// Download one tool or model. Progress arrives as `tool-progress` events.
#[tauri::command]
pub async fn tools_install(app: AppHandle, ai: State<'_, Ai>, speech: State<'_, Speech>, what: String) -> Result<()> {
    let key = format!("tool:{what}");
    let cancel = ai.flag(&key);
    let w = what.clone();
    let result = speech.tools.install(&what, &cancel, |done, total| {
        let _ = app.emit("tool-progress", Progress { what: w.clone(), done, total });
    })
    .await;
    ai.release(&key);
    result
}

#[tauri::command]
pub fn tools_cancel(ai: State<'_, Ai>, what: String) {
    ai.stop(&format!("tool:{what}"));
}

#[tauri::command]
pub fn tools_remove(speech: State<'_, Speech>, what: String) -> Result<()> {
    speech.tools.remove(&what)
}

/// The videos and recordings inside a scope, and which have a transcript.
#[tauri::command]
pub fn transcript_media(s: State<'_, AppState>, scope: Scope) -> Result<Vec<MediaStatus>> {
    s.with_hub(|h| h.media_in(&scope))
}

#[tauri::command]
pub fn transcript_get(s: State<'_, AppState>, item: String) -> Result<Option<Transcript>> {
    s.with_hub(|h| h.transcript(&item))
}

#[tauri::command]
pub fn transcript_delete(app: AppHandle, s: State<'_, AppState>, item: String) -> Result<()> {
    s.with_hub(|h| h.delete_transcript(&item))?;
    let _ = app.emit("transcript-changed", item);
    Ok(())
}

/// "captions": look for captions only (returns whether any were found).
/// "speech": listen to the audio. Both end by saving the transcript.
#[tauri::command]
pub async fn transcript_make(app: AppHandle, ai: State<'_, Ai>, item: String, how: String) -> Result<bool> {
    let key = format!("tr:{item}");
    let stop = ai.flag(&key);
    let result = if how == "speech" { job::speech(&app, &item, &stop).await.map(|_| true) } else { job::captions(&app, &item, &stop).await.map(|t| t.is_some()) };
    ai.release(&key);
    result
}

#[tauri::command]
pub fn transcript_stop(ai: State<'_, Ai>, item: String) {
    ai.stop(&format!("tr:{item}"));
}
