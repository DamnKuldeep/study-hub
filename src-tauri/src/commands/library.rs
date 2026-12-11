use crate::state::AppState;
use std::path::Path;
use tauri::State;
use studyhub_core::model::{Folder, FolderNode, Item, TrashEntry};
use studyhub_core::Result;

#[tauri::command]
pub fn list_folders(s: State<AppState>) -> Result<Vec<FolderNode>> {
    s.with_hub(|h| h.folders())
}

#[tauri::command]
pub fn create_folder(s: State<AppState>, parent: Option<String>, name: String, color: Option<String>) -> Result<Folder> {
    s.with_hub(|h| h.create_folder(parent.as_deref(), &name, color.as_deref()))
}

#[tauri::command]
pub fn rename_folder(s: State<AppState>, id: String, name: String) -> Result<Folder> {
    s.with_hub(|h| h.rename_folder(&id, &name))
}

#[tauri::command]
pub fn set_folder_color(s: State<AppState>, id: String, color: Option<String>) -> Result<Folder> {
    s.with_hub(|h| h.set_folder_color(&id, color.as_deref()))
}

#[tauri::command]
pub fn move_folder(s: State<AppState>, id: String, parent: Option<String>) -> Result<Folder> {
    s.with_hub(|h| h.move_folder(&id, parent.as_deref()))
}

#[tauri::command]
pub fn trash_folder(s: State<AppState>, id: String) -> Result<()> {
    s.with_hub(|h| h.trash_folder(&id))
}

#[tauri::command]
pub fn list_items(s: State<AppState>, folder: Option<String>) -> Result<Vec<Item>> {
    s.with_hub(|h| h.items_in(folder.as_deref()))
}

#[tauri::command]
pub fn recent_items(s: State<AppState>, limit: i64) -> Result<Vec<Item>> {
    s.with_hub(|h| h.recent_items(limit))
}

/// Copy the chosen files into the library. Originals are never touched.
#[tauri::command]
pub fn import_files(s: State<AppState>, folder: Option<String>, paths: Vec<String>) -> Result<Vec<Item>> {
    s.with_hub(|h| paths.iter().map(|p| h.import_file(folder.as_deref(), Path::new(p))).collect())
}

#[tauri::command]
pub fn rename_item(s: State<AppState>, id: String, title: String) -> Result<Item> {
    s.with_hub(|h| h.rename_item(&id, &title))
}

#[tauri::command]
pub fn move_item(s: State<AppState>, id: String, folder: Option<String>) -> Result<Item> {
    s.with_hub(|h| h.move_item(&id, folder.as_deref()))
}

#[tauri::command]
pub fn set_item_status(s: State<AppState>, id: String, status: String) -> Result<Item> {
    s.with_hub(|h| h.set_status(&id, &status))
}

#[tauri::command]
pub fn trash_item(s: State<AppState>, id: String) -> Result<()> {
    s.with_hub(|h| h.trash_item(&id))
}

#[tauri::command]
pub fn list_trash(s: State<AppState>) -> Result<Vec<TrashEntry>> {
    s.with_hub(|h| h.trash_list())
}

#[tauri::command]
pub fn restore_from_trash(s: State<AppState>, id: String) -> Result<()> {
    s.with_hub(|h| h.restore(&id))
}

#[tauri::command]
pub fn empty_trash(s: State<AppState>) -> Result<usize> {
    s.with_hub(|h| h.empty_trash())
}

/// Start a new Markdown page in a folder.
#[tauri::command]
pub fn create_page(s: State<AppState>, folder: Option<String>, title: String, body: String) -> Result<Item> {
    s.with_hub(|h| h.create_page(folder.as_deref(), &title, &body))
}

#[tauri::command]
pub fn read_page(s: State<AppState>, id: String) -> Result<String> {
    s.with_hub(|h| h.read_page(&id))
}

#[tauri::command]
pub fn save_page(s: State<AppState>, id: String, body: String) -> Result<Item> {
    s.with_hub(|h| h.save_page(&id, &body))
}

#[tauri::command]
pub fn duplicate_page(s: State<AppState>, id: String) -> Result<Item> {
    s.with_hub(|h| h.duplicate_page(&id))
}

/// Save a copy of a stored file where the user chose in the save dialog.
#[tauri::command]
pub fn export_item(s: State<AppState>, id: String, path: String) -> Result<()> {
    if path.trim().is_empty() {
        return Err(studyhub_core::Error::Invalid("Choose where to save the file.".into()));
    }
    s.with_hub(|h| h.export_copy(&id, Path::new(&path)))
}
