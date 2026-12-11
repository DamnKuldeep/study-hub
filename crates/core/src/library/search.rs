//! Searching everything: titles, notes, highlights, canvas names and the text inside documents.
//! The index itself is kept current by triggers (see migration 0008); this file adds the
//! document text (which only the app can extract) and runs queries.

use crate::knowledge::store;
use crate::library::{folders, tags};
use crate::{Error, Result};
use rusqlite::types::Value;
use rusqlite::{params, params_from_iter, Connection};
use serde::{Deserialize, Serialize};

const MAX_QUERY_WORDS: usize = 8;
const MAX_PAGE_CHARS: usize = 200_000;
const MAX_TEXT_FILE_BYTES: u64 = 2 * 1024 * 1024;
const LINES_PER_CHUNK: usize = 40;
const PER_ITEM: usize = 3;
/// Marks around matched words in snippets. The UI turns them into highlighting.
pub const OPEN: char = '\u{1}';
pub const CLOSE: char = '\u{2}';

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Hit {
    /// item | note | mark | canvas | doc
    pub kind: String,
    pub item_id: String,
    pub item_title: String,
    pub item_kind: String,
    pub anchor: Option<String>,
    pub snippet: String,
}

/// Turn what someone typed into a safe FTS5 query: every word must appear, the last one may be unfinished.
fn fts_query(text: &str) -> Option<String> {
    let words: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .take(MAX_QUERY_WORDS)
        .map(|w| w.to_lowercase())
        .collect();
    let last = words.len().checked_sub(1)?;
    Some(words.iter().enumerate().map(|(i, w)| if i == last { format!("\"{w}\"*") } else { format!("\"{w}\"") }).collect::<Vec<_>>().join(" "))
}

/// Narrows a search. Everything left empty means "no limit".
#[derive(Debug, Default, Clone, Deserialize)]
pub struct Filter {
    /// Only these kinds of item (pdf, video, playlist, text, code, html, image, media, office, other).
    #[serde(default)]
    pub item_kinds: Vec<String>,
    /// Only inside this folder and its subfolders; "unsorted" means files not in any folder.
    #[serde(default)]
    pub folder: Option<String>,
    /// Only items with this tag.
    #[serde(default)]
    pub tag: Option<String>,
    /// Only look in these places: item (titles), note, mark (highlights), canvas, doc (text inside files).
    #[serde(default)]
    pub parts: Vec<String>,
}

pub fn query(conn: &Connection, text: &str, limit: usize, filter: &Filter) -> Result<Vec<Hit>> {
    let Some(q) = fts_query(text) else { return Ok(Vec::new()) };
    let mut sql = String::from(
        "SELECT search.kind, search.item_id, search.anchor, i.title, i.kind,
                snippet(search, 1, char(1), char(2), '…', 14), snippet(search, 0, char(1), char(2), '…', 10)
         FROM search JOIN items i ON i.id = search.item_id
         WHERE search MATCH ? AND i.trashed_at IS NULL",
    );
    let mut args: Vec<Value> = vec![Value::Text(q)];
    let marks = |n: usize| vec!["?"; n].join(",");
    if !filter.item_kinds.is_empty() {
        sql.push_str(&format!(" AND i.kind IN ({})", marks(filter.item_kinds.len())));
        args.extend(filter.item_kinds.iter().cloned().map(Value::Text));
    }
    if !filter.parts.is_empty() {
        sql.push_str(&format!(" AND search.kind IN ({})", marks(filter.parts.len())));
        args.extend(filter.parts.iter().cloned().map(Value::Text));
    }
    match filter.folder.as_deref() {
        None | Some("") => {}
        Some("unsorted") => sql.push_str(" AND i.folder_id IS NULL"),
        Some(id) => {
            let ids = folders::descendants(conn, id)?;
            sql.push_str(&format!(" AND i.folder_id IN ({})", marks(ids.len())));
            args.extend(ids.into_iter().map(Value::Text));
        }
    }
    if let Some(tag) = filter.tag.as_deref().filter(|t| !t.trim().is_empty()) {
        sql.push_str(" AND i.id IN (SELECT it.item_id FROM item_tags it JOIN tags t ON t.id = it.tag_id WHERE t.name = ?)");
        args.push(Value::Text(tags::normalize(tag)?));
    }
    sql.push_str(" ORDER BY bm25(search, 8.0, 1.0) LIMIT ?");
    args.push(Value::Integer((limit * 6) as i64));
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params_from_iter(args), |r| {
        let anchor: String = r.get(2)?;
        let body: String = r.get(5)?;
        let title: String = r.get(6)?;
        Ok(Hit {
            kind: r.get(0)?,
            item_id: r.get(1)?,
            anchor: (!anchor.is_empty()).then_some(anchor),
            item_title: r.get(3)?,
            item_kind: r.get(4)?,
            snippet: if body.trim().is_empty() { title } else { body },
        })
    })?;
    // A long document can match on many pages; keep the best few per item so others still show.
    let mut seen: std::collections::HashMap<String, usize> = Default::default();
    let mut out = Vec::new();
    for hit in rows {
        let hit = hit?;
        let n = seen.entry(hit.item_id.clone()).or_insert(0);
        if *n < PER_ITEM {
            *n += 1;
            out.push(hit);
        }
        if out.len() >= limit {
            break;
        }
    }
    Ok(out)
}

/// Has this document's text been indexed yet? (A document with no text still gets a marker.)
pub fn is_indexed(conn: &Connection, item: &str) -> Result<bool> {
    let n: i64 = conn.query_row("SELECT COUNT(*) FROM search WHERE kind = 'doc' AND item_id = ?1", params![item], |r| r.get(0))?;
    Ok(n > 0)
}

/// Replace the indexed text of a document. `pages` are (page number, text); empty pages are skipped.
pub fn index_pages(conn: &Connection, item: &str, pages: &[(i64, String)]) -> Result<()> {
    if pages.iter().any(|(p, _)| *p < 1) {
        return Err(Error::Invalid("Page numbers start at 1.".into()));
    }
    // pages with no text of their own use what a vision model read from them earlier, if anything
    let read = crate::library::scans::ocr_text(conn, item)?;
    let mut blank = Vec::new();
    let blocks: Vec<(String, String)> = pages
        .iter()
        .map(|(p, t)| {
            if t.trim().is_empty() {
                match read.iter().find(|(rp, _)| rp == p) {
                    Some((_, text)) => return (format!("p:{p}"), text.clone()),
                    None => blank.push(*p),
                }
            }
            (format!("p:{p}"), t.clone())
        })
        .collect();
    crate::library::scans::note_pages(conn, item, pages.iter().map(|(p, _)| *p).max().unwrap_or(0), &blank)?;
    index_blocks(conn, item, "p:0", &blocks)
}

/// Replace the indexed text of an item with positioned blocks: ("p:3", text), ("t:90", text), ("l:40", text).
/// `marker` is the anchor of the "this has been indexed" row, even for something with no text.
pub fn index_blocks(conn: &Connection, item: &str, marker: &str, blocks: &[(String, String)]) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    tx.execute("DELETE FROM search WHERE kind = 'doc' AND item_id = ?1", params![item])?;
    tx.execute("INSERT INTO search(title, body, kind, item_id, ref, anchor) VALUES ('', '', 'doc', ?1, ?1, ?2)", params![item, marker])?;
    let mut kept: Vec<(String, String)> = Vec::new();
    for (anchor, text) in blocks {
        let text: String = text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(MAX_PAGE_CHARS).collect();
        if text.is_empty() {
            continue;
        }
        tx.execute("INSERT INTO search(title, body, kind, item_id, ref, anchor) VALUES ('', ?2, 'doc', ?1, ?1, ?3)", params![item, text, anchor])?;
        kept.push((anchor.clone(), text));
    }
    store::replace_item(&tx, item, &kept)?;
    tx.commit()?;
    Ok(())
}

/// Forget an item's indexed text (its transcript was deleted, say).
pub fn clear_doc(conn: &Connection, item: &str) -> Result<()> {
    conn.execute("DELETE FROM search WHERE kind = 'doc' AND item_id = ?1", params![item])?;
    conn.execute("DELETE FROM chunks WHERE item_id = ?1", params![item])?;
    conn.execute("DELETE FROM chunk_state WHERE item_id = ?1", params![item])?;
    Ok(())
}

/// Index a plain-text or code file by blocks of lines, so a hit can say roughly where it is.
pub fn index_text_file(conn: &Connection, item: &str, path: &std::path::Path) -> Result<()> {
    if std::fs::metadata(path)?.len() > MAX_TEXT_FILE_BYTES {
        return index_pages(conn, item, &[]);
    }
    let text = String::from_utf8_lossy(&std::fs::read(path)?).into_owned();
    let lines: Vec<&str> = text.lines().collect();
    let mut blocks: Vec<(String, String)> = Vec::new();
    let tx = conn.unchecked_transaction()?;
    tx.execute("DELETE FROM search WHERE kind = 'doc' AND item_id = ?1", params![item])?;
    tx.execute("INSERT INTO search(title, body, kind, item_id, ref, anchor) VALUES ('', '', 'doc', ?1, ?1, 'l:0')", params![item])?;
    for (i, chunk) in lines.chunks(LINES_PER_CHUNK).enumerate() {
        let body = chunk.join(" ");
        if body.trim().is_empty() {
            continue;
        }
        tx.execute(
            "INSERT INTO search(title, body, kind, item_id, ref, anchor) VALUES ('', ?2, 'doc', ?1, ?1, ?3)",
            params![item, body, format!("l:{}", i * LINES_PER_CHUNK + 1)],
        )?;
        blocks.push((format!("l:{}", i * LINES_PER_CHUNK + 1), body));
    }
    store::replace_item(&tx, item, &blocks)?;
    tx.commit()?;
    Ok(())
}
