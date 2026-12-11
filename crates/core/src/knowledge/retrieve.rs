//! Finding the passages that answer a question: keyword search and meaning search, merged.

use super::store::decode;
use crate::library::{folders, tags};
use crate::Result;
use rusqlite::types::Value;
use rusqlite::{params, params_from_iter, Connection};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// How many candidates each kind of search contributes before merging.
const CANDIDATES: usize = 40;
/// A passage from one item is skipped once this many are already chosen, so one long file can't crowd out the rest.
const PER_ITEM: usize = 4;
/// Standard constant for merging rankings; larger flattens the difference between ranks.
const RRF_K: f32 = 60.0;

/// What the AI may read. Everything empty means the whole library.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scope {
    #[serde(default)]
    pub items: Vec<String>,
    /// Folder ids; "unsorted" means files in no folder. Subfolders are included.
    #[serde(default)]
    pub folders: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Passage {
    pub id: i64,
    pub item_id: String,
    pub item_title: String,
    pub item_kind: String,
    pub anchor: String,
    pub ord: i64,
    pub text: String,
    /// Meaning similarity to the question (1 = same), when vectors were available.
    pub similarity: Option<f32>,
    /// Did it also match by keyword?
    pub keyword: bool,
}

impl Scope {
    /// A short string that is the same for the same scope, so a chat about "this file" can be found again.
    pub fn key(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        parts.extend(self.items.iter().map(|x| format!("i:{x}")));
        parts.extend(self.folders.iter().map(|x| format!("f:{x}")));
        parts.extend(self.tags.iter().map(|x| format!("t:{x}")));
        parts.sort();
        if parts.is_empty() { "all".into() } else { parts.join(",") }
    }
}

/// The condition (on the `items` table) and arguments for what a scope covers, or None for everything.
fn scope_where(conn: &Connection, scope: &Scope) -> Result<Option<(String, Vec<Value>)>> {
    let mut parts: Vec<String> = Vec::new();
    let mut args: Vec<Value> = Vec::new();
    let marks = |n: usize| vec!["?"; n].join(",");
    if !scope.items.is_empty() {
        // A playlist stands for all of its videos.
        parts.push(format!("id IN ({0}) OR parent_id IN ({0})", marks(scope.items.len())));
        args.extend(scope.items.iter().cloned().map(Value::Text));
        args.extend(scope.items.iter().cloned().map(Value::Text));
    }
    let mut folder_ids = Vec::new();
    for f in &scope.folders {
        if f == "unsorted" {
            parts.push("folder_id IS NULL".into());
        } else {
            folder_ids.extend(folders::descendants(conn, f)?);
        }
    }
    if !folder_ids.is_empty() {
        parts.push(format!("folder_id IN ({0}) OR parent_id IN (SELECT id FROM items WHERE folder_id IN ({0}))", marks(folder_ids.len())));
        args.extend(folder_ids.iter().cloned().map(Value::Text));
        args.extend(folder_ids.into_iter().map(Value::Text));
    }
    if !scope.tags.is_empty() {
        parts.push(format!("id IN (SELECT it.item_id FROM item_tags it JOIN tags t ON t.id = it.tag_id WHERE t.name IN ({}))", marks(scope.tags.len())));
        for t in &scope.tags {
            args.push(Value::Text(tags::normalize(t)?));
        }
    }
    Ok((!parts.is_empty()).then(|| (parts.join(" OR "), args)))
}

/// The same, as a clause for queries over passages (`c.item_id`).
fn scope_sql(conn: &Connection, scope: &Scope) -> Result<(String, Vec<Value>)> {
    Ok(match scope_where(conn, scope)? {
        Some((cond, args)) => (format!(" AND c.item_id IN (SELECT id FROM items WHERE {cond})"), args),
        None => (String::new(), Vec::new()),
    })
}

/// The videos and recordings a scope covers, and whether each has a transcript yet.
pub fn scope_media(conn: &Connection, scope: &Scope) -> Result<Vec<crate::library::transcripts::MediaStatus>> {
    let (cond, args) = match scope_where(conn, scope)? {
        Some((c, a)) => (format!(" AND i.id IN (SELECT id FROM items WHERE {c})"), a),
        None => (String::new(), Vec::new()),
    };
    let sql = format!(
        "SELECT i.id, i.title, i.kind, t.source FROM items i LEFT JOIN transcripts t ON t.item_id = i.id
         WHERE i.kind IN ('video', 'media') AND i.trashed_at IS NULL{cond} ORDER BY i.title COLLATE NOCASE LIMIT 200"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params_from_iter(args), |r| Ok(crate::library::transcripts::MediaStatus { item_id: r.get(0)?, title: r.get(1)?, kind: r.get(2)?, source: r.get(3)? }))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

const STOP: &[&str] = &[
    "the", "and", "for", "are", "but", "not", "you", "all", "any", "can", "had", "her", "was", "one", "our", "out", "his", "how", "its", "who", "did", "does", "this", "that",
    "with", "from", "what", "when", "where", "which", "why", "about", "into", "than", "then", "them", "they", "have", "has", "been", "were", "will", "would", "could", "should",
    "there", "their", "your", "tell", "explain", "mean", "means", "give", "show",
];

/// Any of the meaningful words may match; passages with more of them rank higher.
fn fts_any(text: &str) -> Option<String> {
    let mut words: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric())
        .map(str::to_lowercase)
        .filter(|w| w.chars().count() >= 3 && !STOP.contains(&w.as_str()))
        .collect();
    words.sort();
    words.dedup();
    words.truncate(16);
    (!words.is_empty()).then(|| words.iter().map(|w| format!("\"{w}\"")).collect::<Vec<_>>().join(" OR "))
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// One way of asking: words to match, and optionally a meaning vector (already normalised, with the model that made it).
/// `weight` says how much its ranking counts when the rankings are merged.
#[derive(Debug, Clone)]
pub struct Query {
    pub text: String,
    pub vec: Option<(String, Vec<f32>)>,
    pub weight: f32,
}

impl Query {
    pub fn words(text: impl Into<String>, weight: f32) -> Self {
        Self { text: text.into(), vec: None, weight }
    }
}

/// The best passages for a question. `query_vec` (already normalised, from `model`) adds meaning
/// search; without it only keywords are used.
pub fn retrieve(conn: &Connection, text: &str, query_vec: Option<(&str, &[f32])>, scope: &Scope, k: usize) -> Result<Vec<Passage>> {
    let q = Query { text: text.to_string(), vec: query_vec.map(|(m, v)| (m.to_string(), v.to_vec())), weight: 1.0 };
    retrieve_many(conn, &[q], scope, k)
}

/// Merge several rankings (reciprocal rank fusion): `lists` are ids best first, each with a weight.
/// A passage found by several lists, or high in one, comes first. Ties go to the lower id, so the order is stable.
pub fn fuse(lists: &[(Vec<i64>, f32)]) -> Vec<(i64, f32)> {
    let mut score: HashMap<i64, f32> = HashMap::new();
    for (ids, weight) in lists {
        for (rank, id) in ids.iter().enumerate() {
            *score.entry(*id).or_default() += weight / (RRF_K + rank as f32);
        }
    }
    let mut ranked: Vec<(i64, f32)> = score.into_iter().collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    ranked
}

/// Ask in several ways at once (the question itself, other wordings, a sample answer) and merge what each finds.
pub fn retrieve_many(conn: &Connection, queries: &[Query], scope: &Scope, k: usize) -> Result<Vec<Passage>> {
    let (clause, scope_args) = scope_sql(conn, scope)?;
    let fts_sql = format!(
        "SELECT c.id FROM chunk_fts JOIN chunks c ON c.id = chunk_fts.rowid JOIN items i ON i.id = c.item_id
         WHERE chunk_fts MATCH ? AND i.trashed_at IS NULL{clause} ORDER BY bm25(chunk_fts) LIMIT {CANDIDATES}"
    );
    let vec_sql = format!(
        "SELECT c.id, v.vec FROM chunk_vecs v JOIN chunks c ON c.id = v.chunk_id JOIN items i ON i.id = c.item_id
         WHERE v.model = ? AND i.trashed_at IS NULL{clause}"
    );

    let mut lists: Vec<(Vec<i64>, f32)> = Vec::new();
    let mut keyword_hits: std::collections::HashSet<i64> = Default::default();
    let mut similarity: HashMap<i64, f32> = HashMap::new();
    for q in queries {
        // keyword candidates, best first
        if let Some(m) = fts_any(&q.text) {
            let mut args = vec![Value::Text(m)];
            args.extend(scope_args.clone());
            let mut stmt = conn.prepare(&fts_sql)?;
            let ids: Vec<i64> = stmt.query_map(params_from_iter(args), |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
            keyword_hits.extend(ids.iter().copied());
            lists.push((ids, q.weight));
        }
        // meaning candidates, best first
        if let Some((model, qv)) = &q.vec {
            let mut args = vec![Value::Text(model.clone())];
            args.extend(scope_args.clone());
            let mut stmt = conn.prepare(&vec_sql)?;
            let mut rows = stmt.query(params_from_iter(args))?;
            let mut meaning: Vec<(i64, f32)> = Vec::new();
            while let Some(r) = rows.next()? {
                let (id, blob): (i64, Vec<u8>) = (r.get(0)?, r.get(1)?);
                let v = decode(&blob);
                if v.len() == qv.len() {
                    meaning.push((id, dot(qv, &v)));
                }
            }
            meaning.sort_by(|a, b| b.1.total_cmp(&a.1));
            meaning.truncate(CANDIDATES);
            for (id, sim) in &meaning {
                let e = similarity.entry(*id).or_insert(*sim);
                *e = e.max(*sim);
            }
            lists.push((meaning.iter().map(|(id, _)| *id).collect(), q.weight));
        }
    }
    let ranked = fuse(&lists);
    let keyword = keyword_hits;

    let mut out: Vec<Passage> = Vec::new();
    let mut per_item: HashMap<String, usize> = HashMap::new();
    let mut overflow: Vec<Passage> = Vec::new();
    let mut get = conn.prepare("SELECT c.item_id, i.title, i.kind, c.anchor, c.ord, c.text FROM chunks c JOIN items i ON i.id = c.item_id WHERE c.id = ?1")?;
    for (id, _) in ranked {
        let (item_id, item_title, item_kind, anchor, ord, text): (String, String, String, String, i64, String) =
            get.query_row(params![id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?;
        let n = per_item.entry(item_id.clone()).or_default();
        let p = Passage { id, item_id, item_title, item_kind, anchor, ord, text, similarity: similarity.get(&id).copied(), keyword: keyword.contains(&id) };
        if *n >= PER_ITEM {
            overflow.push(p);
            continue;
        }
        *n += 1;
        out.push(p);
        if out.len() >= k {
            break;
        }
    }
    // The cap only spreads the answer over several files. When there are too few files to fill `k`, the rest follow
    // in rank order, so a search inside one long file isn't cut to a handful.
    for p in overflow {
        if out.len() >= k {
            break;
        }
        out.push(p);
    }
    Ok(out)
}

/// What a scope contains: how many files have readable text, and how many passages that is.
#[derive(Debug, Serialize, PartialEq)]
pub struct ScopeInfo {
    pub items: i64,
    pub passages: i64,
}

pub fn scope_info(conn: &Connection, scope: &Scope) -> Result<ScopeInfo> {
    let (clause, args) = scope_sql(conn, scope)?;
    let sql = format!("SELECT COUNT(DISTINCT c.item_id), COUNT(*) FROM chunks c JOIN items i ON i.id = c.item_id WHERE i.trashed_at IS NULL{clause}");
    Ok(conn.query_row(&sql, params_from_iter(args), |r| Ok(ScopeInfo { items: r.get(0)?, passages: r.get(1)? }))?)
}

/// `k` passages spread evenly through everything in a scope, file by file in reading order. For
/// jobs that need the whole of the sources (study material), where no single question applies.
pub fn sample(conn: &Connection, scope: &Scope, k: usize) -> Result<Vec<Passage>> {
    let (clause, args) = scope_sql(conn, scope)?;
    let sql = format!(
        "SELECT c.id, c.item_id, i.title, i.kind, c.anchor, c.ord, c.text FROM chunks c JOIN items i ON i.id = c.item_id
         WHERE i.trashed_at IS NULL{clause} ORDER BY i.title COLLATE NOCASE, i.id, c.ord"
    );
    let mut stmt = conn.prepare(&sql)?;
    let all: Vec<Passage> = stmt
        .query_map(params_from_iter(args), |r| {
            Ok(Passage { id: r.get(0)?, item_id: r.get(1)?, item_title: r.get(2)?, item_kind: r.get(3)?, anchor: r.get(4)?, ord: r.get(5)?, text: r.get(6)?, similarity: None, keyword: false })
        })?
        .collect::<std::result::Result<_, _>>()?;
    if all.len() <= k || k == 0 {
        return Ok(all);
    }
    Ok((0..k).map(|i| all[i * (all.len() - 1) / (k - 1).max(1)].clone()).collect())
}

/// `k` passages spread evenly through one item, in reading order. For questions about the whole file
/// ("summarise this"), where the best keyword match is the wrong place to look.
pub fn spread(conn: &Connection, item: &str, k: usize) -> Result<Vec<Passage>> {
    let mut stmt = conn.prepare(
        "SELECT c.id, i.title, i.kind, c.anchor, c.ord, c.text FROM chunks c JOIN items i ON i.id = c.item_id
         WHERE c.item_id = ?1 AND i.trashed_at IS NULL ORDER BY c.ord",
    )?;
    let all: Vec<Passage> = stmt
        .query_map(params![item], |r| {
            Ok(Passage { id: r.get(0)?, item_id: item.to_string(), item_title: r.get(1)?, item_kind: r.get(2)?, anchor: r.get(3)?, ord: r.get(4)?, text: r.get(5)?, similarity: None, keyword: false })
        })?
        .collect::<std::result::Result<_, _>>()?;
    if all.len() <= k || k == 0 {
        return Ok(all);
    }
    // Take the first and last, and evenly spaced ones between.
    Ok((0..k).map(|i| all[i * (all.len() - 1) / (k - 1).max(1)].clone()).collect())
}

/// The passages right before and after one, so a quoted passage can be read in context.
pub fn neighbours(conn: &Connection, passage: &Passage, each_side: usize) -> Result<Vec<Passage>> {
    let mut stmt = conn.prepare(
        "SELECT c.id, c.anchor, c.ord, c.text FROM chunks c
         WHERE c.item_id = ?1 AND c.ord BETWEEN ?2 AND ?3 AND c.id <> ?4 ORDER BY c.ord",
    )?;
    let (lo, hi) = (passage.ord - each_side as i64, passage.ord + each_side as i64);
    let rows = stmt.query_map(params![passage.item_id, lo, hi, passage.id], |r| {
        Ok(Passage {
            id: r.get(0)?,
            item_id: passage.item_id.clone(),
            item_title: passage.item_title.clone(),
            item_kind: passage.item_kind.clone(),
            anchor: r.get(1)?,
            ord: r.get(2)?,
            text: r.get(3)?,
            similarity: None,
            keyword: false,
        })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// A file inside a scope, with how many passages of it can be read.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ScopeItem {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub passages: i64,
}

/// The files a scope covers (up to `limit`) and how many there are in all.
pub fn scope_items(conn: &Connection, scope: &Scope, limit: usize) -> Result<(Vec<ScopeItem>, i64)> {
    let (cond, args) = match scope_where(conn, scope)? {
        Some((c, a)) => (format!(" AND i.id IN (SELECT id FROM items WHERE {c})"), a),
        None => (String::new(), Vec::new()),
    };
    let base = format!("FROM items i WHERE i.trashed_at IS NULL AND i.kind NOT IN ('playlist', 'canvas'){cond}");
    let total: i64 = conn.query_row(&format!("SELECT COUNT(*) {base}"), params_from_iter(args.clone()), |r| r.get(0))?;
    let sql = format!("SELECT i.id, i.title, i.kind, (SELECT COUNT(*) FROM chunks c WHERE c.item_id = i.id) {base} ORDER BY i.title COLLATE NOCASE LIMIT {limit}");
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params_from_iter(args), |r| Ok(ScopeItem { id: r.get(0)?, title: r.get(1)?, kind: r.get(2)?, passages: r.get(3)? }))?;
    Ok((rows.collect::<std::result::Result<_, _>>()?, total))
}

fn anchor_parts(anchor: &str) -> (&str, i64) {
    let (k, n) = anchor.split_once(':').unwrap_or(("", ""));
    (k, n.parse().unwrap_or(0))
}

/// `count` passages of one item in reading order, starting where `anchor` says ("p:5", "t:330", "l:40") or at
/// the next position after it; "start" begins at the top.
pub fn passages_from(conn: &Connection, item: &str, anchor: &str, count: usize) -> Result<Vec<Passage>> {
    let mut stmt = conn.prepare(
        "SELECT c.id, i.title, i.kind, c.anchor, c.ord, c.text FROM chunks c JOIN items i ON i.id = c.item_id
         WHERE c.item_id = ?1 AND i.trashed_at IS NULL ORDER BY c.ord",
    )?;
    let all: Vec<Passage> = stmt
        .query_map(params![item], |r| {
            Ok(Passage { id: r.get(0)?, item_id: item.to_string(), item_title: r.get(1)?, item_kind: r.get(2)?, anchor: r.get(3)?, ord: r.get(4)?, text: r.get(5)?, similarity: None, keyword: false })
        })?
        .collect::<std::result::Result<_, _>>()?;
    let (kind, want) = anchor_parts(anchor);
    let start = if anchor == "start" || kind.is_empty() {
        0
    } else {
        all.iter().position(|p| {
            let (k, n) = anchor_parts(&p.anchor);
            k == kind && n >= want
        }).unwrap_or(0)
    };
    Ok(all.into_iter().skip(start).take(count.clamp(1, 12)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::knowledge::store;

    fn add(conn: &Connection, id: &str, title: &str, text: &str) {
        conn.execute("INSERT INTO items(id, kind, title, created_at, updated_at) VALUES (?1, 'pdf', ?2, 0, 0)", params![id, title]).unwrap();
        store::replace_item(conn, id, &[("p1".to_string(), text.to_string())]).unwrap();
    }

    #[test]
    fn fusion_prefers_what_several_lists_agree_on() {
        let r = fuse(&[(vec![1, 2, 3], 1.0), (vec![3, 2, 9], 1.0)]);
        let ids: Vec<i64> = r.iter().map(|x| x.0).collect();
        assert_eq!(&ids[..2], &[3, 2]);
        assert!(ids.iter().position(|x| *x == 1) > Some(1));
        // a list with more weight counts for more
        let r = fuse(&[(vec![1], 0.5), (vec![2], 1.0)]);
        assert_eq!(r[0].0, 2);
        // the same input always gives the same order
        assert_eq!(fuse(&[(vec![5], 1.0), (vec![4], 1.0)])[0].0, 4);
    }

    #[test]
    fn another_wording_finds_what_the_question_missed() {
        let conn = crate::db::open_memory().unwrap();
        add(&conn, "a", "Notes", "Backpropagation computes gradients of the loss with respect to each weight using the chain rule.");
        add(&conn, "b", "Other", "The cafeteria opens at eight and serves lunch until two.");
        let scope = Scope { items: vec!["a".into(), "b".into()], ..Scope::default() };
        // the question's own words are not in the text
        let none = retrieve(&conn, "how do neural nets learn?", None, &scope, 5).unwrap();
        assert!(none.is_empty());
        // a sample answer in the source's vocabulary is
        let both = retrieve_many(&conn, &[Query::words("how do neural nets learn?", 1.0), Query::words("training uses backpropagation and the chain rule to update each weight", 0.8)], &scope, 5).unwrap();
        assert_eq!(both.len(), 1);
        assert_eq!(both[0].item_id, "a");
    }

    #[test]
    fn one_long_file_is_not_cut_to_the_per_file_cap() {
        let conn = crate::db::open_memory().unwrap();
        conn.execute("INSERT INTO items(id, kind, title, created_at, updated_at) VALUES ('a', 'pdf', 'Long', 0, 0)", []).unwrap();
        let blocks: Vec<(String, String)> = (0..12).map(|i| (format!("p{i}"), format!("{}. The optimiser updates the weights at every step number {i}.", "Gradient descent is explained here ".repeat(8)))).collect();
        store::replace_item(&conn, "a", &blocks).unwrap();
        let scope = Scope { items: vec!["a".into()], ..Scope::default() };
        let got = retrieve(&conn, "gradient descent optimiser weights", None, &scope, 8).unwrap();
        assert!(got.len() > PER_ITEM, "got {}", got.len());
    }

    #[test]
    fn a_trashed_item_is_never_returned() {
        let conn = crate::db::open_memory().unwrap();
        add(&conn, "a", "Notes", "gradient descent minimises the loss");
        conn.execute("UPDATE items SET trashed_at = 1 WHERE id = 'a'", []).unwrap();
        let scope = Scope { items: vec!["a".into()], ..Scope::default() };
        assert!(retrieve(&conn, "gradient descent", None, &scope, 5).unwrap().is_empty());
    }
}
