use crate::model::{Folder, FolderNode};
use crate::util::{new_id, now};
use crate::{Error, Result};
use rusqlite::{params, Connection, OptionalExtension, Row};

const COLS: &str = "id, parent_id, name, color, sort";

fn map(r: &Row) -> rusqlite::Result<Folder> {
    Ok(Folder { id: r.get(0)?, parent_id: r.get(1)?, name: r.get(2)?, color: r.get(3)?, sort: r.get(4)? })
}

pub fn get(conn: &Connection, id: &str) -> Result<Folder> {
    conn.query_row(&format!("SELECT {COLS} FROM folders WHERE id = ?1 AND trashed_at IS NULL"), params![id], map)
        .optional()?
        .ok_or_else(|| Error::NotFound(format!("folder {id}")))
}

fn clean_name(name: &str) -> Result<String> {
    let n = name.trim();
    if n.is_empty() {
        return Err(Error::Invalid("A folder needs a name.".into()));
    }
    if n.chars().count() > 120 {
        return Err(Error::Invalid("That folder name is too long.".into()));
    }
    Ok(n.to_string())
}

fn name_taken(conn: &Connection, parent: Option<&str>, name: &str, except: Option<&str>) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM folders
           WHERE parent_id IS ?1 AND lower(name) = lower(?2) AND trashed_at IS NULL AND id IS NOT ?3)",
        params![parent, name, except],
        |r| r.get(0),
    )?)
}

pub fn create(conn: &Connection, parent: Option<&str>, name: &str, color: Option<&str>) -> Result<Folder> {
    let name = clean_name(name)?;
    if let Some(p) = parent {
        get(conn, p)?;
    }
    if name_taken(conn, parent, &name, None)? {
        return Err(Error::Invalid(format!("There is already a folder called \"{name}\" here.")));
    }
    let sort: i64 = conn.query_row(
        "SELECT COALESCE(MAX(sort), 0) + 1 FROM folders WHERE parent_id IS ?1",
        params![parent],
        |r| r.get(0),
    )?;
    let id = new_id();
    conn.execute(
        "INSERT INTO folders(id, parent_id, name, color, sort, created_at) VALUES(?1, ?2, ?3, ?4, ?5, ?6)",
        params![id, parent, name, color, sort, now()],
    )?;
    get(conn, &id)
}

pub fn rename(conn: &Connection, id: &str, name: &str) -> Result<Folder> {
    let name = clean_name(name)?;
    let f = get(conn, id)?;
    if name_taken(conn, f.parent_id.as_deref(), &name, Some(id))? {
        return Err(Error::Invalid(format!("There is already a folder called \"{name}\" here.")));
    }
    conn.execute("UPDATE folders SET name = ?1 WHERE id = ?2", params![name, id])?;
    get(conn, id)
}

pub fn set_color(conn: &Connection, id: &str, color: Option<&str>) -> Result<Folder> {
    get(conn, id)?;
    conn.execute("UPDATE folders SET color = ?1 WHERE id = ?2", params![color, id])?;
    get(conn, id)
}

pub fn move_to(conn: &Connection, id: &str, new_parent: Option<&str>) -> Result<Folder> {
    let f = get(conn, id)?;
    if let Some(p) = new_parent {
        get(conn, p)?;
        if descendants(conn, id)?.iter().any(|d| d == p) {
            return Err(Error::Invalid("A folder can't be moved into itself.".into()));
        }
    }
    if name_taken(conn, new_parent, &f.name, Some(id))? {
        return Err(Error::Invalid(format!("There is already a folder called \"{}\" there.", f.name)));
    }
    conn.execute("UPDATE folders SET parent_id = ?1 WHERE id = ?2", params![new_parent, id])?;
    get(conn, id)
}

/// Every live folder, each with its direct item count. The UI builds the tree.
pub fn list(conn: &Connection) -> Result<Vec<FolderNode>> {
    let mut stmt = conn.prepare(
        "SELECT f.id, f.parent_id, f.name, f.color, f.sort,
                (SELECT COUNT(*) FROM items i WHERE i.folder_id = f.id AND i.parent_id IS NULL AND i.trashed_at IS NULL)
         FROM folders f WHERE f.trashed_at IS NULL ORDER BY f.sort, lower(f.name)",
    )?;
    let rows = stmt.query_map([], |r| Ok(FolderNode { folder: map(r)?, item_count: r.get(5)? }))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// The folder itself and everything below it that is not already in the trash.
pub fn descendants(conn: &Connection, id: &str) -> Result<Vec<String>> {
    let mut stmt = conn.prepare(
        "WITH RECURSIVE sub(id) AS (
            SELECT ?1
            UNION ALL
            SELECT f.id FROM folders f JOIN sub s ON f.parent_id = s.id WHERE f.trashed_at IS NULL
         ) SELECT id FROM sub",
    )?;
    let rows = stmt.query_map(params![id], |r| r.get(0))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}
