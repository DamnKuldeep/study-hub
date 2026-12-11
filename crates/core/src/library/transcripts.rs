//! Transcripts of videos and recordings.

use crate::library::search;
use crate::util::now;
use crate::{Error, Result};
use rusqlite::{params, Connection};
use serde::Serialize;

/// Lines are joined into windows about this long (seconds) so a passage means something on its own and its time is close.
const WINDOW_SECONDS: f64 = 45.0;
const WINDOW_CHARS: usize = 900;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Segment {
    pub start: f64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Transcript {
    pub item_id: String,
    pub source: String,
    pub lang: String,
    pub segments: Vec<Segment>,
    pub created_at: i64,
}

/// Which video or recording has a transcript, and where it came from.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct MediaStatus {
    pub item_id: String,
    pub title: String,
    pub kind: String,
    pub source: Option<String>,
}

/// Windows of text with the second each begins at, as the anchors search and citations use ("t:754").
pub fn blocks(segments: &[Segment]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut cur: Option<(f64, String)> = None;
    for s in segments {
        let text = s.text.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.is_empty() {
            continue;
        }
        match cur.as_mut() {
            Some((start, body)) if s.start - *start < WINDOW_SECONDS && body.len() + text.len() < WINDOW_CHARS => {
                body.push(' ');
                body.push_str(&text);
            }
            _ => {
                if let Some((start, body)) = cur.take() {
                    out.push((format!("t:{}", start.max(0.0) as i64), body));
                }
                cur = Some((s.start, text));
            }
        }
    }
    if let Some((start, body)) = cur {
        out.push((format!("t:{}", start.max(0.0) as i64), body));
    }
    out
}

pub fn save(conn: &Connection, item: &str, source: &str, lang: &str, segments: &[Segment]) -> Result<Transcript> {
    if segments.iter().all(|s| s.text.trim().is_empty()) {
        return Err(Error::Invalid("The transcript came out empty.".into()));
    }
    let rows: Vec<(f64, &str)> = segments.iter().map(|s| (s.start, s.text.as_str())).collect();
    let json = serde_json::to_string(&rows).map_err(|e| Error::Invalid(e.to_string()))?;
    conn.execute(
        "INSERT INTO transcripts(item_id, source, lang, segments, created_at) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(item_id) DO UPDATE SET source = ?2, lang = ?3, segments = ?4, created_at = ?5",
        params![item, source, lang, json, now()],
    )?;
    search::index_blocks(conn, item, "t:0", &blocks(segments))?;
    get(conn, item)?.ok_or_else(|| Error::NotFound("The transcript was not saved.".into()))
}

pub fn get(conn: &Connection, item: &str) -> Result<Option<Transcript>> {
    let row = conn.query_row("SELECT source, lang, segments, created_at FROM transcripts WHERE item_id = ?1", params![item], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, i64>(3)?))
    });
    let Ok((source, lang, json, created_at)) = row else { return Ok(None) };
    let rows: Vec<(f64, String)> = serde_json::from_str(&json).unwrap_or_default();
    Ok(Some(Transcript { item_id: item.to_string(), source, lang, segments: rows.into_iter().map(|(start, text)| Segment { start, text }).collect(), created_at }))
}

pub fn delete(conn: &Connection, item: &str) -> Result<()> {
    conn.execute("DELETE FROM transcripts WHERE item_id = ?1", params![item])?;
    search::clear_doc(conn, item)
}

pub fn source_of(conn: &Connection, item: &str) -> Option<String> {
    conn.query_row("SELECT source FROM transcripts WHERE item_id = ?1", params![item], |r| r.get(0)).ok()
}
