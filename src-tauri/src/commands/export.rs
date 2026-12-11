//! Writes an exported file (image, PDF, drawing) to the place the user picked in the save dialog.

use base64::{engine::general_purpose::STANDARD, Engine};
use studyhub_core::{Error, Result};

#[tauri::command]
pub fn save_export(path: String, data: String) -> Result<()> {
    if path.trim().is_empty() {
        return Err(Error::Invalid("Choose where to save the file.".into()));
    }
    let bytes = STANDARD.decode(data.trim()).map_err(|_| Error::Invalid("The export couldn't be prepared.".into()))?;
    std::fs::write(path, bytes)?;
    Ok(())
}
