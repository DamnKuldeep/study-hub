//! Tags.

use crate::state::AppState;
use std::collections::HashMap;
use studyhub_core::library::tags::TagCount;
use studyhub_core::model::Item;
use studyhub_core::Result;
use tauri::State;

#[tauri::command]
pub fn tags(s: State<AppState>) -> Result<Vec<TagCount>> {
    s.with_hub(|h| h.tags())
}

#[tauri::command]
pub fn item_tags(s: State<AppState>) -> Result<HashMap<String, Vec<String>>> {
    s.with_hub(|h| h.item_tags())
}

#[tauri::command]
pub fn add_tag(s: State<AppState>, item: String, name: String) -> Result<Vec<String>> {
    s.with_hub(|h| h.add_tag(&item, &name))
}

#[tauri::command]
pub fn remove_tag(s: State<AppState>, item: String, name: String) -> Result<Vec<String>> {
    s.with_hub(|h| h.remove_tag(&item, &name))
}

#[tauri::command]
pub fn items_with_tag(s: State<AppState>, name: String) -> Result<Vec<Item>> {
    s.with_hub(|h| h.items_with_tag(&name))
}
