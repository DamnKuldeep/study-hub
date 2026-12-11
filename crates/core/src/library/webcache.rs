//! Web pages the AI has read, kept for a day so the same page isn't fetched twice.

use crate::util::now;
use crate::Result;
use rusqlite::{params, Connection};

/// A page read earlier (title, text), if it is newer than `max_age` seconds.
pub fn cached_page(conn: &Connection, url: &str, max_age: i64) -> Option<(String, String)> {
    conn.query_row("SELECT title, body FROM web_cache WHERE url = ?1 AND fetched_at > ?2", params![url, now() - max_age], |r| Ok((r.get(0)?, r.get(1)?))).ok()
}

/// Keep a page for later. Pages older than a week are forgotten.
pub fn store_page(conn: &Connection, url: &str, title: &str, body: &str) -> Result<()> {
    conn.execute("DELETE FROM web_cache WHERE fetched_at < ?1", params![now() - 7 * 86_400])?;
    conn.execute("INSERT INTO web_cache(url, title, body, fetched_at) VALUES (?1, ?2, ?3, ?4) ON CONFLICT(url) DO UPDATE SET title = ?2, body = ?3, fetched_at = ?4", params![url, title, body, now()])?;
    Ok(())
}
