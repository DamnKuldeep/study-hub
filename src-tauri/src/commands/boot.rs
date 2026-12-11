use crate::state::AppState;
use serde::Serialize;
use std::path::PathBuf;
use tauri::{AppHandle, Manager, State};
use studyhub_core::{Error, Result};

#[derive(Serialize)]
pub struct BootState {
    configured: bool,
    data_dir: Option<String>,
    suggested_dir: String,
}

#[tauri::command]
pub fn boot_state(app: AppHandle, state: State<AppState>) -> Result<BootState> {
    let suggested = app
        .path()
        .home_dir()
        .map(|d| d.join("StudyHub"))
        .unwrap_or_else(|_| PathBuf::from("StudyHub"));
    Ok(BootState {
        configured: state.hub.lock().unwrap().is_some(),
        data_dir: state.data_dir().map(|p| p.to_string_lossy().into_owned()),
        suggested_dir: suggested.to_string_lossy().into_owned(),
    })
}

#[tauri::command]
pub fn complete_setup(state: State<AppState>, data_dir: String) -> Result<()> {
    let dir = PathBuf::from(data_dir.trim());
    if dir.as_os_str().is_empty() {
        return Err(Error::Invalid("Choose a folder for your data.".into()));
    }
    state.configure(&dir)
}
