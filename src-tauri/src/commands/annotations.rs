//! Highlights, comments and pen strokes on PDFs.

use crate::state::AppState;
use studyhub_core::model::Annotation;
use studyhub_core::Result;
use tauri::State;

#[tauri::command]
pub fn list_annotations(s: State<AppState>, item: String) -> Result<Vec<Annotation>> {
    s.with_hub(|h| h.annotations(&item))
}

#[tauri::command]
pub fn add_annotation(s: State<AppState>, item: String, page: i64, kind: String, color: String, data: String) -> Result<Annotation> {
    s.with_hub(|h| h.add_annotation(&item, page, &kind, &color, &data))
}

#[tauri::command]
pub fn set_annotation_comment(s: State<AppState>, id: String, comment: String) -> Result<Annotation> {
    s.with_hub(|h| h.set_annotation_comment(&id, &comment))
}

#[tauri::command]
pub fn set_annotation_data(s: State<AppState>, id: String, data: String) -> Result<Annotation> {
    s.with_hub(|h| h.set_annotation_data(&id, &data))
}

#[tauri::command]
pub fn set_annotation_color(s: State<AppState>, id: String, color: String) -> Result<Annotation> {
    s.with_hub(|h| h.set_annotation_color(&id, &color))
}

#[tauri::command]
pub fn delete_annotation(s: State<AppState>, id: String) -> Result<()> {
    s.with_hub(|h| h.delete_annotation(&id))
}
