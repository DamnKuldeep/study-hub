//! Watch and reading progress. A video counts as done at 95%. Anything else (a PDF, say) only
//! remembers where you are: its status is for you to set.

use crate::library::items;
use crate::model::Item;
use crate::util::now;
use crate::{Error, Result};
use rusqlite::{params, Connection};

const DONE_AT: f64 = 0.95;

pub fn save(conn: &Connection, id: &str, seconds: i64, duration: Option<i64>) -> Result<Item> {
    let item = items::get(conn, id)?;
    if item.kind != "video" {
        return position_only(conn, &item, seconds, duration);
    }
    let duration = duration.filter(|d| *d > 0).unwrap_or(item.duration);
    let seconds = seconds.max(0);
    // Never move a finished video back to "reading" just because it was replayed.
    let status = if duration > 0 && seconds as f64 >= duration as f64 * DONE_AT {
        "done"
    } else if item.status == "done" {
        "done"
    } else if seconds > 0 {
        "reading"
    } else {
        item.status.as_str()
    };
    let progress = if status == "done" && item.status == "done" { item.progress.max(seconds) } else { seconds };
    conn.execute(
        "UPDATE items SET progress = ?1, duration = ?2, status = ?3, updated_at = ?4 WHERE id = ?5",
        params![progress, duration, status, now(), id],
    )?;
    items::get(conn, id)
}

/// Remember the position (a page number, for documents) and the length. Scrolling around
/// never touches the status: that changes only when you set it, take notes or mark progress.
fn position_only(conn: &Connection, item: &Item, position: i64, length: Option<i64>) -> Result<Item> {
    let length = length.filter(|n| *n > 0).unwrap_or(item.duration);
    conn.execute(
        "UPDATE items SET progress = ?1, duration = ?2 WHERE id = ?3",
        params![position.max(0), length, item.id],
    )?;
    items::get(conn, &item.id)
}

/// Record the page you've finished reading up to. 0 clears it. It can't pass the page count
/// once that is known. A "To read" item becomes "Reading"; marking progress never completes it.
pub fn set_read_to(conn: &Connection, id: &str, page: i64) -> Result<Item> {
    let item = items::get(conn, id)?;
    if item.kind == "video" || item.kind == "playlist" {
        return Err(Error::Invalid("Only documents have pages to count.".into()));
    }
    if page < 0 || (item.duration > 0 && page > item.duration) || page > 100_000 {
        return Err(Error::Invalid(if item.duration > 0 {
            format!("Pick a page from 0 to {}.", item.duration)
        } else {
            "That page number isn't valid.".into()
        }));
    }
    let status = if item.status == "new" && page > 0 { "reading" } else { item.status.as_str() };
    conn.execute("UPDATE items SET read_to = ?1, status = ?2, updated_at = ?3 WHERE id = ?4", params![page, status, now(), id])?;
    items::get(conn, id)
}
