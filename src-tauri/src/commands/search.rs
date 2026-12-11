//! Search, and the text extraction that feeds it.

use crate::state::AppState;
use studyhub_core::library::search::{Filter, Hit};
use studyhub_core::model::Item;
use studyhub_core::{Error, Result};
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

const RESULTS: usize = 40;

#[tauri::command]
pub fn search(s: State<AppState>, text: String, filter: Option<Filter>) -> Result<Vec<Hit>> {
    let filter = filter.unwrap_or_default();
    s.with_hub(|h| h.search(&text, RESULTS, &filter))
}

/// PDFs whose text hasn't been read into the search index yet.
#[tauri::command]
pub fn unindexed_pdfs(s: State<AppState>) -> Result<Vec<Item>> {
    s.with_hub(|h| h.unindexed_pdfs())
}

/// The text of a document, page by page, as extracted by the viewer.
#[tauri::command]
pub fn index_document(s: State<AppState>, item: String, pages: Vec<(i64, String)>) -> Result<()> {
    s.with_hub(|h| h.index_pages(&item, &pages))
}

/// Open a stored file in whatever app the computer uses for that type.
#[tauri::command]
pub fn open_externally(app: AppHandle, s: State<AppState>, id: String) -> Result<()> {
    let path = s.with_hub(|h| h.file_path(&h.item(&id)?).ok_or_else(|| Error::Invalid("This item has no file.".into())))?;
    app.opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(|e| Error::Invalid(format!("Couldn't open the file: {e}")))
}
