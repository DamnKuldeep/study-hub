//! Highlights, comments and pen strokes on PDF pages.

use crate::library::items;
use crate::model::Annotation;
use crate::util::{new_id, now};
use crate::{Error, Result};
use rusqlite::{params, Connection, OptionalExtension, Row};

const MAX_PAGE: i64 = 100_000;
const MAX_DATA_BYTES: usize = 1 << 20;
const MAX_COMMENT_CHARS: usize = 10_000;
const SELECT: &str = "SELECT id, item_id, page, kind, color, data, comment, created_at, updated_at FROM annotations";

fn map(r: &Row) -> rusqlite::Result<Annotation> {
    Ok(Annotation {
        id: r.get(0)?,
        item_id: r.get(1)?,
        page: r.get(2)?,
        kind: r.get(3)?,
        color: r.get(4)?,
        data: r.get(5)?,
        comment: r.get(6)?,
        created_at: r.get(7)?,
        updated_at: r.get(8)?,
    })
}

fn get(conn: &Connection, id: &str) -> Result<Annotation> {
    conn.query_row(&format!("{SELECT} WHERE id = ?1"), params![id], map)
        .optional()?
        .ok_or_else(|| Error::NotFound(format!("annotation {id}")))
}

fn valid_color(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|ch| ch.is_ascii_hexdigit())
}

fn check_data(data: &str) -> Result<()> {
    if data.len() > MAX_DATA_BYTES || serde_json::from_str::<serde_json::Value>(data).is_err() {
        return Err(Error::Invalid("That mark couldn't be saved.".into()));
    }
    Ok(())
}

pub fn add(conn: &Connection, item: &str, page: i64, kind: &str, color: &str, data: &str) -> Result<Annotation> {
    items::get(conn, item)?;
    if !(1..=MAX_PAGE).contains(&page) {
        return Err(Error::Invalid("That page number isn't valid.".into()));
    }
    if !["highlight", "ink", "text"].contains(&kind) {
        return Err(Error::Invalid("Unknown kind of mark.".into()));
    }
    if !valid_color(color) {
        return Err(Error::Invalid("Colours look like #ffd54a.".into()));
    }
    check_data(data)?;
    let (id, ts) = (new_id(), now());
    conn.execute(
        "INSERT INTO annotations(id, item_id, page, kind, color, data, created_at, updated_at) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
        params![id, item, page, kind, color, data, ts],
    )?;
    get(conn, &id)
}

/// Everything marked in one document, by page then age.
pub fn list(conn: &Connection, item: &str) -> Result<Vec<Annotation>> {
    let mut stmt = conn.prepare(&format!("{SELECT} WHERE item_id = ?1 ORDER BY page, created_at"))?;
    let rows = stmt.query_map(params![item], map)?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// Set or clear the comment on a mark (an empty comment clears it).
pub fn set_comment(conn: &Connection, id: &str, comment: &str) -> Result<Annotation> {
    get(conn, id)?;
    let comment = comment.trim();
    if comment.chars().count() > MAX_COMMENT_CHARS {
        return Err(Error::Invalid("That comment is too long.".into()));
    }
    let value = (!comment.is_empty()).then_some(comment);
    conn.execute("UPDATE annotations SET comment = ?1, updated_at = ?2 WHERE id = ?3", params![value, now(), id])?;
    get(conn, id)
}

/// Replace a mark's shape (e.g. edited text).
pub fn set_data(conn: &Connection, id: &str, data: &str) -> Result<Annotation> {
    get(conn, id)?;
    check_data(data)?;
    conn.execute("UPDATE annotations SET data = ?1, updated_at = ?2 WHERE id = ?3", params![data, now(), id])?;
    get(conn, id)
}

pub fn set_color(conn: &Connection, id: &str, color: &str) -> Result<Annotation> {
    get(conn, id)?;
    if !valid_color(color) {
        return Err(Error::Invalid("Colours look like #ffd54a.".into()));
    }
    conn.execute("UPDATE annotations SET color = ?1, updated_at = ?2 WHERE id = ?3", params![color, now(), id])?;
    get(conn, id)
}

pub fn delete(conn: &Connection, id: &str) -> Result<()> {
    conn.execute("DELETE FROM annotations WHERE id = ?1", params![id])?;
    Ok(())
}
