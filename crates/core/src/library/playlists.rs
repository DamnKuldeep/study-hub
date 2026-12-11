//! Playlists (e.g. from YouTube): one playlist item that owns its video items.

use crate::library::{folders, items};
use crate::model::Item;
use crate::util::{new_id, now};
use crate::Result;
use rusqlite::{params, Connection};

pub struct NewVideo {
    pub external_id: String,
    pub title: String,
    pub duration: i64,
}

pub struct NewPlaylist {
    pub external_id: String,
    pub title: String,
    pub url: String,
    pub videos: Vec<NewVideo>,
}

fn insert_video(conn: &Connection, folder: Option<&str>, parent: Option<&str>, pos: i64, url: &str, v: &NewVideo) -> Result<String> {
    let (id, ts) = (new_id(), now());
    conn.execute(
        "INSERT INTO items(id, folder_id, kind, title, source, parent_id, position, external_id, duration, created_at, updated_at)
         VALUES(?1, ?2, 'video', ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)",
        params![id, folder, v.title, url, parent, pos, v.external_id, v.duration, ts],
    )?;
    Ok(id)
}

pub fn add_playlist(conn: &Connection, folder: Option<&str>, p: &NewPlaylist) -> Result<Item> {
    if let Some(f) = folder {
        folders::get(conn, f)?;
    }
    let (id, ts) = (new_id(), now());
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO items(id, folder_id, kind, title, source, external_id, created_at, updated_at)
         VALUES(?1, ?2, 'playlist', ?3, ?4, ?5, ?6, ?6)",
        params![id, folder, p.title, p.url, p.external_id, ts],
    )?;
    for (i, v) in p.videos.iter().enumerate() {
        insert_video(&tx, folder, Some(&id), i as i64, &p.url, v)?;
    }
    tx.commit()?;
    items::get(conn, &id)
}

/// A single video that isn't part of a playlist.
pub fn add_video(conn: &Connection, folder: Option<&str>, url: &str, v: &NewVideo) -> Result<Item> {
    if let Some(f) = folder {
        folders::get(conn, f)?;
    }
    let id = insert_video(conn, folder, None, 0, url, v)?;
    items::get(conn, &id)
}

/// Add videos that appeared in the playlist since it was imported. Returns how many were new.
pub fn add_missing(conn: &Connection, playlist: &str, videos: &[NewVideo]) -> Result<usize> {
    let pl = items::get(conn, playlist)?;
    let tx = conn.unchecked_transaction()?;
    let mut next: i64 = tx.query_row("SELECT COALESCE(MAX(position) + 1, 0) FROM items WHERE parent_id = ?1", params![playlist], |r| r.get(0))?;
    let mut added = 0;
    for v in videos {
        let known: i64 = tx.query_row(
            "SELECT COUNT(*) FROM items WHERE parent_id = ?1 AND external_id = ?2",
            params![playlist, v.external_id],
            |r| r.get(0),
        )?;
        if known == 0 {
            insert_video(&tx, pl.folder_id.as_deref(), Some(playlist), next, pl.source.as_deref().unwrap_or(""), v)?;
            next += 1;
            added += 1;
        }
    }
    tx.commit()?;
    Ok(added)
}

pub fn videos(conn: &Connection, playlist: &str) -> Result<Vec<Item>> {
    let mut stmt = conn.prepare(&format!(
        "{} WHERE i.parent_id = ?1 AND i.trashed_at IS NULL ORDER BY i.position",
        items::SELECT
    ))?;
    let rows = stmt.query_map(params![playlist], items::map)?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// YouTube ids of the videos the user left out of this playlist.
pub fn skipped(conn: &Connection, playlist: &str) -> Result<Vec<String>> {
    let mut stmt = conn.prepare("SELECT external_id FROM playlist_skipped WHERE playlist_id = ?1")?;
    let rows = stmt.query_map(params![playlist], |r| r.get(0))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// YouTube ids of every video the playlist has had, including ones sitting in the trash.
pub fn known(conn: &Connection, playlist: &str) -> Result<Vec<String>> {
    let mut stmt = conn.prepare("SELECT external_id FROM items WHERE parent_id = ?1 AND external_id IS NOT NULL")?;
    let rows = stmt.query_map(params![playlist], |r| r.get(0))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// Remember videos that should not be offered again as new.
pub fn skip(conn: &Connection, playlist: &str, ids: &[String]) -> Result<()> {
    items::get(conn, playlist)?;
    for id in ids {
        conn.execute("INSERT OR IGNORE INTO playlist_skipped(playlist_id, external_id) VALUES(?1, ?2)", params![playlist, id])?;
    }
    Ok(())
}

/// Add the chosen videos (they stop being "skipped"), and remember the ones left out.
/// A video that was removed earlier and is still in the trash comes back with its progress and notes.
/// Returns how many were added or brought back.
pub fn add_chosen(conn: &Connection, playlist: &str, add: &[NewVideo], leave_out: &[String]) -> Result<usize> {
    let pl = items::get(conn, playlist)?;
    let tx = conn.unchecked_transaction()?;
    let mut next: i64 = tx.query_row("SELECT COALESCE(MAX(position) + 1, 0) FROM items WHERE parent_id = ?1", params![playlist], |r| r.get(0))?;
    let mut changed = 0;
    for v in add {
        tx.execute("DELETE FROM playlist_skipped WHERE playlist_id = ?1 AND external_id = ?2", params![playlist, v.external_id])?;
        let existing: Option<(String, Option<i64>)> = tx
            .query_row("SELECT id, trashed_at FROM items WHERE parent_id = ?1 AND external_id = ?2", params![playlist, v.external_id], |r| Ok((r.get(0)?, r.get(1)?)))
            .ok();
        match existing {
            Some((_, None)) => {}
            Some((id, Some(_))) => {
                tx.execute("UPDATE items SET trashed_at = NULL, trash_batch = NULL WHERE id = ?1", params![id])?;
                changed += 1;
            }
            None => {
                insert_video(&tx, pl.folder_id.as_deref(), Some(playlist), next, pl.source.as_deref().unwrap_or(""), v)?;
                next += 1;
                changed += 1;
            }
        }
    }
    for id in leave_out {
        tx.execute("INSERT OR IGNORE INTO playlist_skipped(playlist_id, external_id) VALUES(?1, ?2)", params![playlist, id])?;
    }
    tx.commit()?;
    Ok(changed)
}

/// Take one video out of its playlist. It goes to the trash (restorable) and is remembered as left out.
pub fn remove_video(conn: &Connection, video: &str) -> Result<()> {
    let v = items::get(conn, video)?;
    let (Some(parent), Some(ext)) = (v.parent_id.as_deref(), v.external_id.as_deref()) else {
        return Err(crate::Error::Invalid("That video isn't part of a playlist.".into()));
    };
    crate::library::trash::trash_item(conn, video)?;
    conn.execute("INSERT OR IGNORE INTO playlist_skipped(playlist_id, external_id) VALUES(?1, ?2)", params![parent, ext])?;
    Ok(())
}
