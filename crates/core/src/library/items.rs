use crate::model::{Item, ItemKind};
use crate::util::{new_id, now};
use crate::vault::Vault;
use crate::{library::{folders, search}, Error, Result};
use rusqlite::{params, Connection, OptionalExtension, Row};
use std::path::Path;

pub(crate) const SELECT: &str = "SELECT i.id, i.folder_id, i.kind, i.title, i.source, i.blob_hash, b.ext, i.size,
       i.status, i.created_at, i.updated_at, i.parent_id, i.external_id, i.position, i.duration, i.progress,
       (SELECT COUNT(*) FROM items c WHERE c.parent_id = i.id AND c.trashed_at IS NULL),
       (SELECT COUNT(*) FROM items c WHERE c.parent_id = i.id AND c.trashed_at IS NULL AND c.status = 'done'),
       i.thumb_hash, i.read_to
     FROM items i LEFT JOIN blobs b ON b.hash = i.blob_hash";

pub(crate) fn map(r: &Row) -> rusqlite::Result<Item> {
    Ok(Item {
        id: r.get(0)?,
        folder_id: r.get(1)?,
        kind: r.get(2)?,
        title: r.get(3)?,
        source: r.get(4)?,
        blob_hash: r.get(5)?,
        ext: r.get(6)?,
        size: r.get(7)?,
        status: r.get(8)?,
        created_at: r.get(9)?,
        updated_at: r.get(10)?,
        parent_id: r.get(11)?,
        external_id: r.get(12)?,
        position: r.get(13)?,
        duration: r.get(14)?,
        progress: r.get(15)?,
        child_count: r.get(16)?,
        child_done: r.get(17)?,
        thumb_hash: r.get(18)?,
        read_to: r.get(19)?,
    })
}

pub fn get(conn: &Connection, id: &str) -> Result<Item> {
    conn.query_row(&format!("{SELECT} WHERE i.id = ?1 AND i.trashed_at IS NULL"), params![id], map)
        .optional()?
        .ok_or_else(|| Error::NotFound(format!("item {id}")))
}

/// Copy a file from disk into the vault and add it to the library.
pub fn import_file(conn: &Connection, vault: &Vault, folder: Option<&str>, src: &Path) -> Result<Item> {
    if let Some(f) = folder {
        folders::get(conn, f)?;
    }
    let blob = vault.store_file(src)?;
    let kind = ItemKind::from_ext(blob.ext.as_deref().unwrap_or(""));
    let title = src.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "Untitled".into());
    let source = src.file_name().map(|s| s.to_string_lossy().into_owned());
    let (id, ts) = (new_id(), now());
    let tx = conn.unchecked_transaction()?;
    tx.execute("INSERT OR IGNORE INTO blobs(hash, size, ext) VALUES(?1, ?2, ?3)", params![blob.hash, blob.size, blob.ext])?;
    tx.execute(
        "INSERT INTO items(id, folder_id, kind, title, source, blob_hash, size, created_at, updated_at)
         VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
        params![id, folder, kind.as_str(), title, source, blob.hash, blob.size, ts],
    )?;
    tx.commit()?;
    if matches!(kind, ItemKind::Text | ItemKind::Code | ItemKind::Html) {
        // Searching inside is a bonus: a file that can't be read is still imported.
        let _ = search::index_text_file(conn, &id, &vault.blob_path(&blob.hash, blob.ext.as_deref()));
    }
    get(conn, &id)
}

/// Every live item of one kind.
pub fn all_of_kind(conn: &Connection, kind: &str) -> Result<Vec<Item>> {
    let mut stmt = conn.prepare(&format!("{SELECT} WHERE i.kind = ?1 AND i.trashed_at IS NULL ORDER BY i.created_at"))?;
    let rows = stmt.query_map(params![kind], map)?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

pub fn list_in_folder(conn: &Connection, folder: Option<&str>) -> Result<Vec<Item>> {
    let mut stmt = conn.prepare(&format!(
        "{SELECT} WHERE i.folder_id IS ?1 AND i.parent_id IS NULL AND i.trashed_at IS NULL ORDER BY i.created_at DESC"
    ))?;
    let rows = stmt.query_map(params![folder], map)?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

pub fn recent(conn: &Connection, limit: i64) -> Result<Vec<Item>> {
    let mut stmt = conn.prepare(&format!("{SELECT} WHERE i.parent_id IS NULL AND i.trashed_at IS NULL ORDER BY i.created_at DESC LIMIT ?1"))?;
    let rows = stmt.query_map(params![limit], map)?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

pub fn rename(conn: &Connection, id: &str, title: &str) -> Result<Item> {
    let title = title.trim();
    if title.is_empty() {
        return Err(Error::Invalid("A title can't be empty.".into()));
    }
    get(conn, id)?;
    conn.execute("UPDATE items SET title = ?1, updated_at = ?2 WHERE id = ?3", params![title, now(), id])?;
    get(conn, id)
}

pub fn move_to(conn: &Connection, id: &str, folder: Option<&str>) -> Result<Item> {
    get(conn, id)?;
    if let Some(f) = folder {
        folders::get(conn, f)?;
    }
    conn.execute(
        "UPDATE items SET folder_id = ?1, updated_at = ?2 WHERE id = ?3 OR parent_id = ?3",
        params![folder, now(), id],
    )?;
    get(conn, id)
}

/// Reading status you set by hand (PDFs, papers, files). Videos will track themselves.
pub fn set_status(conn: &Connection, id: &str, status: &str) -> Result<Item> {
    if !["new", "reading", "done"].contains(&status) {
        return Err(Error::Invalid(format!("Unknown status \"{status}\".")));
    }
    get(conn, id)?;
    conn.execute("UPDATE items SET status = ?1, updated_at = ?2 WHERE id = ?3", params![status, now(), id])?;
    get(conn, id)
}

/// Delete vault files that no item points to any more.
pub fn gc_blobs(conn: &Connection, vault: &Vault) -> Result<usize> {
    let orphans: Vec<(String, Option<String>)> = {
        let mut stmt = conn.prepare(
            "SELECT hash, ext FROM blobs
             WHERE hash NOT IN (SELECT blob_hash FROM items WHERE blob_hash IS NOT NULL)
               AND hash NOT IN (SELECT thumb_hash FROM items WHERE thumb_hash IS NOT NULL)",
        )?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect::<std::result::Result<_, _>>()?
    };
    for (hash, ext) in &orphans {
        vault.remove_blob(hash, ext.as_deref())?;
        conn.execute("DELETE FROM blobs WHERE hash = ?1", params![hash])?;
    }
    Ok(orphans.len())
}
