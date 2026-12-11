//! Tags: short lowercase labels you can put on any item.

use crate::library::items;
use crate::model::Item;
use crate::util::new_id;
use crate::{Error, Result};
use rusqlite::{params, Connection};
use serde::Serialize;
use std::collections::HashMap;

const MAX_LEN: usize = 40;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct TagCount {
    pub name: String,
    pub count: i64,
}

/// "  #Linear   Algebra " -> "linear algebra".
pub fn normalize(name: &str) -> Result<String> {
    let n = name.trim().trim_start_matches('#').split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    if n.is_empty() || n.chars().count() > MAX_LEN {
        return Err(Error::Invalid(format!("A tag needs 1 to {MAX_LEN} characters.")));
    }
    Ok(n)
}

pub fn of_item(conn: &Connection, item: &str) -> Result<Vec<String>> {
    let mut stmt = conn.prepare("SELECT t.name FROM item_tags it JOIN tags t ON t.id = it.tag_id WHERE it.item_id = ?1 ORDER BY t.name")?;
    let rows = stmt.query_map(params![item], |r| r.get(0))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// Put a tag on an item (creating the tag if it is new). Returns the item's tags.
pub fn add(conn: &Connection, item: &str, name: &str) -> Result<Vec<String>> {
    let name = normalize(name)?;
    items::get(conn, item)?;
    conn.execute("INSERT OR IGNORE INTO tags(id, name) VALUES(?1, ?2)", params![new_id(), name])?;
    conn.execute(
        "INSERT OR IGNORE INTO item_tags(item_id, tag_id) SELECT ?1, id FROM tags WHERE name = ?2",
        params![item, name],
    )?;
    of_item(conn, item)
}

/// Take a tag off an item. A tag nothing uses any more disappears.
pub fn remove(conn: &Connection, item: &str, name: &str) -> Result<Vec<String>> {
    let name = normalize(name)?;
    conn.execute("DELETE FROM item_tags WHERE item_id = ?1 AND tag_id IN (SELECT id FROM tags WHERE name = ?2)", params![item, name])?;
    conn.execute("DELETE FROM tags WHERE name = ?1 AND id NOT IN (SELECT tag_id FROM item_tags)", params![name])?;
    of_item(conn, item)
}

/// Every tag with the number of (not trashed) items that carry it; unused ones are left out.
pub fn all(conn: &Connection) -> Result<Vec<TagCount>> {
    let mut stmt = conn.prepare(
        "SELECT t.name, COUNT(*) FROM tags t
         JOIN item_tags it ON it.tag_id = t.id JOIN items i ON i.id = it.item_id AND i.trashed_at IS NULL
         GROUP BY t.id ORDER BY t.name",
    )?;
    let rows = stmt.query_map([], |r| Ok(TagCount { name: r.get(0)?, count: r.get(1)? }))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// Item id -> its tags, for every item that has any (so lists can show them without a query per row).
pub fn by_item(conn: &Connection) -> Result<HashMap<String, Vec<String>>> {
    let mut stmt = conn.prepare(
        "SELECT it.item_id, t.name FROM item_tags it JOIN tags t ON t.id = it.tag_id
         JOIN items i ON i.id = it.item_id AND i.trashed_at IS NULL ORDER BY t.name",
    )?;
    let mut map: HashMap<String, Vec<String>> = HashMap::new();
    for row in stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (item, tag) = row?;
        map.entry(item).or_default().push(tag);
    }
    Ok(map)
}

/// Items with this tag, newest first. Videos inside a playlist are included.
pub fn items_with(conn: &Connection, name: &str) -> Result<Vec<Item>> {
    let name = normalize(name)?;
    let mut stmt = conn.prepare(&format!(
        "{} WHERE i.trashed_at IS NULL AND i.id IN
           (SELECT it.item_id FROM item_tags it JOIN tags t ON t.id = it.tag_id WHERE t.name = ?1)
         ORDER BY i.updated_at DESC",
        items::SELECT
    ))?;
    let rows = stmt.query_map(params![name], items::map)?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}
