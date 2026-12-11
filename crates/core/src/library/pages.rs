//! Pages: Markdown documents written inside the app. A page is an ordinary library item
//! (kind text, extension md), so search, tags, folders, the trash and the AI all treat it like any other file.
//! Saving stores the new text as a new vault file and points the item at it.

use crate::library::{folders, items, search};
use crate::model::Item;
use crate::util::{new_id, now};
use crate::vault::Vault;
use crate::{Error, Result};
use rusqlite::{params, Connection};

/// Large enough for a book chapter, small enough that autosave stays instant.
pub const MAX_PAGE_BYTES: usize = 4_000_000;

fn is_page(item: &Item) -> bool {
    item.kind == "text" && matches!(item.ext.as_deref(), Some("md") | Some("markdown"))
}

fn check_body(body: &str) -> Result<()> {
    if body.len() > MAX_PAGE_BYTES {
        return Err(Error::Invalid("This page is too long to save. Split it into two pages.".into()));
    }
    Ok(())
}

/// Start a new page in `folder` (or at the top level).
pub fn create(conn: &Connection, vault: &Vault, folder: Option<&str>, title: &str, body: &str) -> Result<Item> {
    check_body(body)?;
    if let Some(f) = folder {
        folders::get(conn, f)?;
    }
    let title = match title.trim() {
        "" => "Untitled",
        t => t,
    };
    let blob = vault.store_bytes(body.as_bytes(), "md")?;
    let (id, ts) = (new_id(), now());
    let tx = conn.unchecked_transaction()?;
    tx.execute("INSERT OR IGNORE INTO blobs(hash, size, ext) VALUES(?1, ?2, ?3)", params![blob.hash, blob.size, blob.ext])?;
    tx.execute(
        "INSERT INTO items(id, folder_id, kind, title, source, blob_hash, size, created_at, updated_at)
         VALUES(?1, ?2, 'text', ?3, NULL, ?4, ?5, ?6, ?6)",
        params![id, folder, title, blob.hash, blob.size, ts],
    )?;
    tx.commit()?;
    let _ = search::index_text_file(conn, &id, &vault.blob_path(&blob.hash, Some("md")));
    items::get(conn, &id)
}

/// What a page says now.
pub fn read(conn: &Connection, vault: &Vault, id: &str) -> Result<String> {
    let item = items::get(conn, id)?;
    let Some(hash) = item.blob_hash.as_deref() else { return Ok(String::new()) };
    let bytes = std::fs::read(vault.blob_path(hash, item.ext.as_deref()))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Replace a page's text. Only Markdown items can be written to; imported PDFs, code and the like stay as they were.
pub fn save(conn: &Connection, vault: &Vault, id: &str, body: &str) -> Result<Item> {
    check_body(body)?;
    let item = items::get(conn, id)?;
    if !is_page(&item) {
        return Err(Error::Invalid("Only Markdown pages can be edited.".into()));
    }
    let blob = vault.store_bytes(body.as_bytes(), "md")?;
    if item.blob_hash.as_deref() == Some(blob.hash.as_str()) {
        return Ok(item);
    }
    let tx = conn.unchecked_transaction()?;
    tx.execute("INSERT OR IGNORE INTO blobs(hash, size, ext) VALUES(?1, ?2, ?3)", params![blob.hash, blob.size, blob.ext])?;
    tx.execute("UPDATE items SET blob_hash = ?1, size = ?2, updated_at = ?3 WHERE id = ?4", params![blob.hash, blob.size, now(), id])?;
    tx.commit()?;
    let _ = search::index_text_file(conn, id, &vault.blob_path(&blob.hash, Some("md")));
    // Autosave makes many versions; keep only the one in use unless something else shares it.
    if let Some(old) = item.blob_hash.as_deref() {
        drop_if_unused(conn, vault, old, item.ext.as_deref())?;
    }
    items::get(conn, id)
}

/// A copy of a page next to the original.
pub fn duplicate(conn: &Connection, vault: &Vault, id: &str) -> Result<Item> {
    let item = items::get(conn, id)?;
    if !is_page(&item) {
        return Err(Error::Invalid("Only Markdown pages can be duplicated here.".into()));
    }
    let body = read(conn, vault, id)?;
    create(conn, vault, item.folder_id.as_deref(), &format!("{} (copy)", item.title), &body)
}

fn drop_if_unused(conn: &Connection, vault: &Vault, hash: &str, ext: Option<&str>) -> Result<()> {
    let used: i64 = conn.query_row(
        "SELECT (SELECT COUNT(*) FROM items WHERE blob_hash = ?1 OR thumb_hash = ?1)",
        params![hash],
        |r| r.get(0),
    )?;
    if used == 0 {
        vault.remove_blob(hash, ext)?;
        conn.execute("DELETE FROM blobs WHERE hash = ?1", params![hash])?;
    }
    Ok(())
}
