//! Pages with no text of their own. A scan has pictures of words; a vision model can read them, and what it
//! read is kept so the page is searchable like any other.

use crate::library::search;
use crate::{Error, Result};
use rusqlite::{params, Connection};
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
pub struct ScanInfo {
    /// Pages in the document (0 when not known yet).
    pub total: i64,
    /// Pages that still have no readable text, in order.
    pub blank: Vec<i64>,
}

/// Remember how many pages a document has and which of them had no text (called while indexing).
pub(crate) fn note_pages(conn: &Connection, item: &str, total: i64, blank: &[i64]) -> Result<()> {
    conn.execute("INSERT INTO doc_pages(item_id, total) VALUES (?1, ?2) ON CONFLICT(item_id) DO UPDATE SET total = ?2", params![item, total])?;
    conn.execute("DELETE FROM page_gaps WHERE item_id = ?1", params![item])?;
    for p in blank {
        conn.execute("INSERT OR IGNORE INTO page_gaps(item_id, page) VALUES (?1, ?2)", params![item, p])?;
    }
    Ok(())
}

/// What was read from a page's picture earlier, for every page of a document that has such text.
pub(crate) fn ocr_text(conn: &Connection, item: &str) -> Result<Vec<(i64, String)>> {
    let mut stmt = conn.prepare("SELECT page, text FROM ocr_pages WHERE item_id = ?1 ORDER BY page")?;
    let rows = stmt.query_map(params![item], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

pub fn info(conn: &Connection, item: &str) -> Result<ScanInfo> {
    let total: i64 = conn.query_row("SELECT COALESCE((SELECT total FROM doc_pages WHERE item_id = ?1), 0)", params![item], |r| r.get(0))?;
    let mut stmt = conn.prepare("SELECT page FROM page_gaps WHERE item_id = ?1 ORDER BY page")?;
    let blank = stmt.query_map(params![item], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
    Ok(ScanInfo { total, blank })
}

pub fn has_page_info(conn: &Connection, item: &str) -> Result<bool> {
    Ok(conn.query_row("SELECT COUNT(*) FROM doc_pages WHERE item_id = ?1", params![item], |r| r.get::<_, i64>(0))? > 0)
}

fn page_of(anchor: &str) -> i64 {
    anchor.strip_prefix("p:").and_then(|n| n.parse().ok()).unwrap_or(0)
}

/// Keep the text a vision model read from a page, and make it searchable.
pub fn save_ocr(conn: &Connection, item: &str, page: i64, text: &str) -> Result<()> {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if page < 1 || text.is_empty() {
        return Err(Error::Invalid("There was no text to keep for that page.".into()));
    }
    conn.execute("INSERT INTO ocr_pages(item_id, page, text) VALUES (?1, ?2, ?3) ON CONFLICT(item_id, page) DO UPDATE SET text = ?3", params![item, page, text])?;
    conn.execute("DELETE FROM page_gaps WHERE item_id = ?1 AND page = ?2", params![item, page])?;
    // Rebuild the passages: what is there now, plus this page, in page order.
    let mut stmt = conn.prepare("SELECT anchor, text FROM chunks WHERE item_id = ?1 ORDER BY ord")?;
    let mut blocks: Vec<(String, String)> = stmt.query_map(params![item], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<std::result::Result<_, _>>()?;
    blocks.retain(|(a, _)| page_of(a) != page);
    blocks.push((format!("p:{page}"), text));
    blocks.sort_by_key(|(a, _)| page_of(a)); // stable: pieces of one page stay in order
    search::index_blocks(conn, item, "p:0", &blocks)
}
