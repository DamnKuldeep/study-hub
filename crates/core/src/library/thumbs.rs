//! Thumbnails for videos (and the playlists that hold them). The picture is downloaded
//! by the app shell and stored in the vault, so it keeps working offline.

use crate::vault::Vault;
use crate::{Error, Result};
use rusqlite::{params, Connection};

pub const EXT: &str = "jpg";

/// Videos with a YouTube id but no thumbnail yet, as (item id, YouTube id).
pub fn missing(conn: &Connection, limit: i64) -> Result<Vec<(String, String)>> {
    let mut stmt = conn.prepare(
        "SELECT id, external_id FROM items
         WHERE kind = 'video' AND external_id IS NOT NULL AND thumb_hash IS NULL AND trashed_at IS NULL
         ORDER BY created_at DESC LIMIT ?1",
    )?;
    let rows = stmt.query_map(params![limit], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// Attach a JPEG to a video. Its playlist borrows the first video's picture until it has one.
pub fn set(conn: &Connection, vault: &Vault, item: &str, bytes: &[u8]) -> Result<()> {
    if !bytes.starts_with(&[0xFF, 0xD8]) || bytes.len() > 2 * 1024 * 1024 {
        return Err(Error::Invalid("That isn't a usable picture.".into()));
    }
    let blob = vault.store_bytes(bytes, EXT)?;
    let tx = conn.unchecked_transaction()?;
    tx.execute("INSERT OR IGNORE INTO blobs(hash, size, ext) VALUES(?1, ?2, ?3)", params![blob.hash, blob.size, EXT])?;
    tx.execute("UPDATE items SET thumb_hash = ?1 WHERE id = ?2", params![blob.hash, item])?;
    tx.execute(
        "UPDATE items SET thumb_hash = (
             SELECT c.thumb_hash FROM items c
             WHERE c.parent_id = items.id AND c.thumb_hash IS NOT NULL AND c.trashed_at IS NULL
             ORDER BY c.position LIMIT 1)
         WHERE id = (SELECT parent_id FROM items WHERE id = ?1) AND thumb_hash IS NULL",
        params![item],
    )?;
    tx.commit()?;
    Ok(())
}
