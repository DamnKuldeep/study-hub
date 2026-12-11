//! Download a backup of the whole library as one .zip, and load one back (on a new computer, or after a reinstall).

use crate::state::AppState;
use serde::Serialize;
use std::path::PathBuf;
use tauri::{AppHandle, Manager, State};
use studyhub_core::backup::{self, Manifest, Storage};
use studyhub_core::{Error, Result};

fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> impl std::future::Future<Output = Result<T>> {
    async move { tauri::async_runtime::spawn_blocking(f).await.map_err(|e| Error::Invalid(e.to_string()))? }
}

fn need_path(path: &str) -> Result<PathBuf> {
    if path.trim().is_empty() {
        return Err(Error::Invalid("Choose a file first.".into()));
    }
    Ok(PathBuf::from(path.trim()))
}

#[tauri::command]
pub async fn backup_create(app: AppHandle, path: String) -> Result<Manifest> {
    let dest = need_path(&path)?;
    blocking(move || {
        let state = app.state::<AppState>();
        // Only the quick database snapshot holds the hub; packing the files does not.
        let prepared = state.with_hub(|h| {
            if dest.starts_with(h.dir().join("files")) {
                return Err(Error::Invalid("Save the backup outside the library's own files folder.".into()));
            }
            h.prepare_backup()
        })?;
        prepared.write(&dest)
    })
    .await
}

#[tauri::command]
pub fn backup_inspect(path: String) -> Result<Manifest> {
    backup::inspect(&need_path(&path)?)
}

#[derive(Serialize)]
pub struct Restored {
    /// Where the data that was there before was kept, if there was any.
    kept_old: Option<String>,
    manifest: Manifest,
}

/// Load a backup. On a fresh install pass the folder to use; otherwise the current library is replaced, and the old one
/// is kept in a "before-restore" folder next to it.
#[tauri::command]
pub async fn backup_restore(app: AppHandle, path: String, data_dir: Option<String>) -> Result<Restored> {
    let zip = need_path(&path)?;
    let chosen = data_dir.filter(|d| !d.trim().is_empty()).map(|d| PathBuf::from(d.trim()));
    blocking(move || {
        let state = app.state::<AppState>();
        let manifest = backup::inspect(&zip)?;
        let dir = chosen.or_else(|| state.data_dir()).ok_or_else(|| Error::Invalid("Choose a folder for your data first.".into()))?;
        // The database has to be closed while its files are swapped.
        let was_open = state.hub.lock().unwrap().take().is_some();
        let outcome = backup::restore(&zip, &dir);
        if outcome.is_ok() || was_open {
            state.configure(&dir)?; // reopens: the new library, or the old one if the restore was refused
        }
        let kept = outcome?;
        Ok(Restored { kept_old: kept.map(|p| p.to_string_lossy().into_owned()), manifest })
    })
    .await
}

#[tauri::command]
pub fn storage_report(s: State<AppState>) -> Result<Storage> {
    s.with_hub(|h| h.storage())
}
