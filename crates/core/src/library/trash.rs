//! Soft delete. Trashing a folder takes everything inside it along as one
//! "batch" named after the folder's id, so restoring puts it all back together.

use crate::library::{folders, items};
use crate::model::TrashEntry;
use crate::util::now;
use crate::vault::Vault;
use crate::{Error, Result};
use rusqlite::{params, Connection};

pub const KEEP_DAYS: i64 = 30;

pub fn trash_folder(conn: &Connection, id: &str) -> Result<()> {
    folders::get(conn, id)?;
    let ids = folders::descendants(conn, id)?;
    let ts = now();
    let tx = conn.unchecked_transaction()?;
    for fid in &ids {
        tx.execute(
            "UPDATE folders SET trashed_at = ?1, trash_batch = ?2 WHERE id = ?3 AND trashed_at IS NULL",
            params![ts, id, fid],
        )?;
        tx.execute(
            "UPDATE items SET trashed_at = ?1, trash_batch = ?2 WHERE folder_id = ?3 AND trashed_at IS NULL",
            params![ts, id, fid],
        )?;
    }
    tx.commit()?;
    Ok(())
}

pub fn trash_item(conn: &Connection, id: &str) -> Result<()> {
    items::get(conn, id)?;
    conn.execute(
        "UPDATE items SET trashed_at = ?1, trash_batch = ?2 WHERE (id = ?2 OR parent_id = ?2) AND trashed_at IS NULL",
        params![now(), id],
    )?;
    Ok(())
}

/// The things you trashed (one entry per batch root), newest first.
pub fn list(conn: &Connection) -> Result<Vec<TrashEntry>> {
    let mut stmt = conn.prepare(
        "SELECT id, 'folder', name, trashed_at FROM folders WHERE trashed_at IS NOT NULL AND trash_batch = id
         UNION ALL
         SELECT id, kind, title, trashed_at FROM items WHERE trashed_at IS NOT NULL AND trash_batch = id
         ORDER BY 4 DESC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(TrashEntry { id: r.get(0)?, kind: r.get(1)?, name: r.get(2)?, trashed_at: r.get(3)? })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// Bring a batch back. If its old parent folder is itself still in the trash,
/// it lands at the top level instead.
pub fn restore(conn: &Connection, batch: &str) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    let a = tx.execute("UPDATE folders SET trashed_at = NULL, trash_batch = NULL WHERE trash_batch = ?1", params![batch])?;
    let b = tx.execute("UPDATE items SET trashed_at = NULL, trash_batch = NULL WHERE trash_batch = ?1", params![batch])?;
    if a + b == 0 {
        return Err(Error::NotFound(format!("trash entry {batch}")));
    }
    tx.execute(
        "UPDATE folders SET parent_id = NULL WHERE id = ?1
           AND parent_id IN (SELECT id FROM folders WHERE trashed_at IS NOT NULL)",
        params![batch],
    )?;
    tx.execute(
        "UPDATE items SET folder_id = NULL WHERE id = ?1
           AND folder_id IN (SELECT id FROM folders WHERE trashed_at IS NOT NULL)",
        params![batch],
    )?;
    tx.commit()?;
    Ok(())
}

/// Permanently delete everything trashed at or before `cutoff`, then remove
/// vault files nothing uses any more. Returns how many entries were deleted.
pub fn purge_before(conn: &Connection, vault: &Vault, cutoff: i64) -> Result<usize> {
    let tx = conn.unchecked_transaction()?;
    let a = tx.execute("DELETE FROM items WHERE trashed_at IS NOT NULL AND trashed_at <= ?1", params![cutoff])?;
    let b = tx.execute("DELETE FROM folders WHERE trashed_at IS NOT NULL AND trashed_at <= ?1", params![cutoff])?;
    tx.commit()?;
    items::gc_blobs(conn, vault)?;
    Ok(a + b)
}

pub fn purge_expired(conn: &Connection, vault: &Vault) -> Result<usize> {
    purge_before(conn, vault, now() - KEEP_DAYS * 86_400)
}

pub fn empty(conn: &Connection, vault: &Vault) -> Result<usize> {
    purge_before(conn, vault, now())
}
