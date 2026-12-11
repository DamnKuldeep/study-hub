//! Notes attached to an item, optionally anchored ("t:93" = video second 93, "p:4" = PDF page 4).

use crate::anchor;
use crate::library::items;
use crate::model::Note;
use crate::util::{new_id, now};
use crate::{Error, Result};
use rusqlite::{params, Connection, OptionalExtension, Row};

const SELECT: &str = "SELECT id, item_id, anchor, body, created_at, updated_at FROM notes";

fn map(r: &Row) -> rusqlite::Result<Note> {
    Ok(Note { id: r.get(0)?, item_id: r.get(1)?, anchor: r.get(2)?, body: r.get(3)?, created_at: r.get(4)?, updated_at: r.get(5)? })
}

fn get(conn: &Connection, id: &str) -> Result<Note> {
    conn.query_row(&format!("{SELECT} WHERE id = ?1"), params![id], map)
        .optional()?
        .ok_or_else(|| Error::NotFound(format!("note {id}")))
}

pub fn add(conn: &Connection, item: &str, anchor: Option<&str>, body: &str) -> Result<Note> {
    let body = body.trim();
    if body.is_empty() {
        return Err(Error::Invalid("A note can't be empty.".into()));
    }
    let anchor = anchor::validate(anchor)?;
    items::get(conn, item)?;
    let (id, ts) = (new_id(), now());
    conn.execute(
        "INSERT INTO notes(id, item_id, anchor, body, created_at, updated_at) VALUES(?1, ?2, ?3, ?4, ?5, ?5)",
        params![id, item, anchor, body, ts],
    )?;
    // Taking notes on a document means you're reading it. (Videos track this through watching.)
    conn.execute(
        "UPDATE items SET status = 'reading', updated_at = ?2 WHERE id = ?1 AND status = 'new' AND kind NOT IN ('video', 'playlist')",
        params![item, ts],
    )?;
    get(conn, &id)
}

pub fn update(conn: &Connection, id: &str, body: &str) -> Result<Note> {
    let body = body.trim();
    if body.is_empty() {
        return Err(Error::Invalid("A note can't be empty.".into()));
    }
    get(conn, id)?;
    conn.execute("UPDATE notes SET body = ?1, updated_at = ?2 WHERE id = ?3", params![body, now(), id])?;
    get(conn, id)
}

/// Move a note to another position (or detach it from time/page with `None`).
pub fn set_anchor(conn: &Connection, id: &str, anchor: Option<&str>) -> Result<Note> {
    let anchor = anchor::validate(anchor)?;
    get(conn, id)?;
    conn.execute("UPDATE notes SET anchor = ?1, updated_at = ?2 WHERE id = ?3", params![anchor, now(), id])?;
    get(conn, id)
}

pub fn delete(conn: &Connection, id: &str) -> Result<()> {
    conn.execute("DELETE FROM notes WHERE id = ?1", params![id])?;
    Ok(())
}

/// Notes for one item: anchored ones in order of position, then loose ones by date.
pub fn list(conn: &Connection, item: &str) -> Result<Vec<Note>> {
    let mut stmt = conn.prepare(&format!(
        "{SELECT} WHERE item_id = ?1 ORDER BY
           CASE WHEN anchor LIKE 't:%' THEN CAST(substr(anchor, 3) AS INTEGER)
                WHEN anchor LIKE 'p:%' THEN CAST(substr(anchor, 3) AS INTEGER) END,
           created_at"
    ))?;
    let rows = stmt.query_map(params![item], map)?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}
