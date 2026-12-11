//! Excalidraw drawings attached to items.

use crate::state::AppState;
use studyhub_core::model::CanvasInfo;
use studyhub_core::Result;
use tauri::State;

#[tauri::command]
pub fn list_canvases(s: State<AppState>, item: String) -> Result<Vec<CanvasInfo>> {
    s.with_hub(|h| h.canvases(&item))
}

#[tauri::command]
pub fn create_canvas(s: State<AppState>, item: String, anchor: Option<String>, title: String) -> Result<CanvasInfo> {
    s.with_hub(|h| h.create_canvas(&item, anchor.as_deref(), &title))
}

#[tauri::command]
pub fn canvas_scene(s: State<AppState>, id: String) -> Result<String> {
    s.with_hub(|h| h.canvas_scene(&id))
}

/// Autosave of unsaved edits.
#[tauri::command]
pub fn save_canvas_draft(s: State<AppState>, id: String, scene: String) -> Result<()> {
    s.with_hub(|h| h.save_canvas_draft(&id, &scene))
}

/// The Save button: unsaved edits become the canvas.
#[tauri::command]
pub fn commit_canvas(s: State<AppState>, id: String, title: Option<String>) -> Result<CanvasInfo> {
    s.with_hub(|h| h.commit_canvas(&id, title.as_deref()))
}

#[tauri::command]
pub fn discard_canvas(s: State<AppState>, id: String) -> Result<()> {
    s.with_hub(|h| h.discard_canvas(&id))
}

#[tauri::command]
pub fn rename_canvas(s: State<AppState>, id: String, title: String) -> Result<CanvasInfo> {
    s.with_hub(|h| h.rename_canvas(&id, &title))
}

#[tauri::command]
pub fn set_canvas_anchor(s: State<AppState>, id: String, anchor: Option<String>) -> Result<CanvasInfo> {
    s.with_hub(|h| h.set_canvas_anchor(&id, anchor.as_deref()))
}

#[tauri::command]
pub fn delete_canvas(s: State<AppState>, id: String) -> Result<()> {
    s.with_hub(|h| h.delete_canvas(&id))
}
