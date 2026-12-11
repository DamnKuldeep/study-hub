//! Keeping passages and their vectors in the database.

use super::chunk;
use crate::Result;
use rusqlite::{params, Connection};
use serde::Serialize;
use sha2::{Digest, Sha256};

/// Replace an item's passages with ones cut from `blocks`. Returns false (and does nothing) when
/// the text is the same as last time, so re-indexing an unchanged file costs nothing.
pub fn replace_item(conn: &Connection, item: &str, blocks: &[(String, String)]) -> Result<bool> {
    let mut h = Sha256::new();
    for (a, t) in blocks {
        h.update(a.as_bytes());
        h.update([0]);
        h.update(t.as_bytes());
        h.update([0]);
    }
    let hash = hex::encode(h.finalize());
    let same: Option<String> = conn.query_row("SELECT hash FROM chunk_state WHERE item_id = ?1", params![item], |r| r.get(0)).ok();
    if same.as_deref() == Some(hash.as_str()) {
        return Ok(false);
    }
    // A savepoint, so this works on its own and inside a caller's transaction.
    conn.execute_batch("SAVEPOINT replace_chunks")?;
    let done = (|| -> Result<()> {
        conn.execute("DELETE FROM chunks WHERE item_id = ?1", params![item])?;
        let mut ins = conn.prepare("INSERT INTO chunks(item_id, ord, anchor, text) VALUES (?1, ?2, ?3, ?4)")?;
        for (ord, p) in chunk::pieces(blocks).iter().enumerate() {
            ins.execute(params![item, ord as i64, p.anchor, p.text])?;
        }
        conn.execute("INSERT INTO chunk_state(item_id, hash) VALUES (?1, ?2) ON CONFLICT(item_id) DO UPDATE SET hash = ?2", params![item, hash])?;
        Ok(())
    })();
    match done {
        Ok(()) => conn.execute_batch("RELEASE replace_chunks")?,
        Err(e) => {
            conn.execute_batch("ROLLBACK TO replace_chunks; RELEASE replace_chunks").ok();
            return Err(e);
        }
    }
    Ok(true)
}

/// Passages that have no vector from `model` yet, oldest first. Passages of trashed items wait.
pub fn pending(conn: &Connection, model: &str, limit: usize) -> Result<Vec<(i64, String)>> {
    let mut stmt = conn.prepare(
        "SELECT c.id, c.text FROM chunks c JOIN items i ON i.id = c.item_id
         WHERE i.trashed_at IS NULL
           AND NOT EXISTS (SELECT 1 FROM chunk_vecs v WHERE v.chunk_id = c.id AND v.model = ?1)
         ORDER BY c.id LIMIT ?2",
    )?;
    let rows = stmt.query_map(params![model, limit as i64], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

pub fn encode(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

pub fn decode(b: &[u8]) -> Vec<f32> {
    b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()
}

/// Scale to length 1, so comparing two vectors is just multiplying them.
pub fn normalise(mut v: Vec<f32>) -> Vec<f32> {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if n > 0.0 {
        v.iter_mut().for_each(|x| *x /= n);
    }
    v
}

pub fn save_vectors(conn: &Connection, model: &str, vectors: &[(i64, Vec<f32>)]) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    {
        let mut ins = tx.prepare("INSERT OR REPLACE INTO chunk_vecs(chunk_id, model, vec) SELECT ?1, ?2, ?3 WHERE EXISTS (SELECT 1 FROM chunks WHERE id = ?1)")?;
        for (id, v) in vectors {
            ins.execute(params![id, model, encode(&normalise(v.clone()))])?;
        }
    }
    tx.commit()?;
    Ok(())
}

/// Forget vectors made by any other model (after switching models they'd only take space).
pub fn drop_other_models(conn: &Connection, keep: &str) -> Result<()> {
    conn.execute("DELETE FROM chunk_vecs WHERE model <> ?1", params![keep])?;
    Ok(())
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Stats {
    /// Items that have been cut into passages.
    pub items: i64,
    pub chunks: i64,
    /// Passages that have a vector from the current model.
    pub embedded: i64,
}

pub fn stats(conn: &Connection, model: &str) -> Result<Stats> {
    let live = "FROM chunks c JOIN items i ON i.id = c.item_id WHERE i.trashed_at IS NULL";
    let one = |sql: String, args: &[&dyn rusqlite::ToSql]| -> Result<i64> { Ok(conn.query_row(&sql, args, |r| r.get(0))?) };
    Ok(Stats {
        items: one(format!("SELECT COUNT(DISTINCT c.item_id) {live}"), &[])?,
        chunks: one(format!("SELECT COUNT(*) {live}"), &[])?,
        embedded: one(format!("SELECT COUNT(*) {live} AND EXISTS (SELECT 1 FROM chunk_vecs v WHERE v.chunk_id = c.id AND v.model = ?1)"), &[&model])?,
    })
}

/// Passages cut before this feature existed come from the older text index; cut them once.
pub fn backfill(conn: &Connection) -> Result<usize> {
    let mut stmt = conn.prepare(
        "SELECT DISTINCT s.item_id FROM search s JOIN items i ON i.id = s.item_id
         WHERE s.kind = 'doc' AND NOT EXISTS (SELECT 1 FROM chunk_state c WHERE c.item_id = s.item_id)",
    )?;
    let todo: Vec<String> = stmt.query_map([], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
    for item in &todo {
        let mut rows = conn.prepare("SELECT anchor, body FROM search WHERE kind = 'doc' AND item_id = ?1 AND body <> '' ORDER BY rowid")?;
        let blocks: Vec<(String, String)> = rows.query_map(params![item], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<std::result::Result<_, _>>()?;
        replace_item(conn, item, &blocks)?;
    }
    Ok(todo.len())
}
