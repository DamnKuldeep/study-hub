//! Excalidraw drawings attached to an item. The scene is opaque JSON owned by the editor.
//!
//! Edits are autosaved to `draft_scene`. Pressing Save promotes the draft to the
//! canvas's real `scene`; discarding drops it. A canvas never saved is itself a draft.

use crate::anchor;
use crate::library::items;
use crate::model::CanvasInfo;
use crate::util::{new_id, now};
use crate::{Error, Result};
use rusqlite::{params, Connection, OptionalExtension, Row};

const MAX_SCENE_BYTES: usize = 30 * 1024 * 1024;
const STALE_DRAFT_SECS: i64 = 86_400;
const SELECT: &str = "SELECT id, item_id, anchor, title, updated_at, saved, draft_scene IS NOT NULL FROM canvases";

fn map(r: &Row) -> rusqlite::Result<CanvasInfo> {
    Ok(CanvasInfo {
        id: r.get(0)?,
        item_id: r.get(1)?,
        anchor: r.get(2)?,
        title: r.get(3)?,
        updated_at: r.get(4)?,
        saved: r.get::<_, i64>(5)? != 0,
        dirty: r.get::<_, i64>(6)? != 0,
    })
}

fn get(conn: &Connection, id: &str) -> Result<CanvasInfo> {
    conn.query_row(&format!("{SELECT} WHERE id = ?1"), params![id], map)
        .optional()?
        .ok_or_else(|| Error::NotFound(format!("canvas {id}")))
}

const DEFAULT_TITLE: &str = "New canvas";

/// Is another canvas of this item already called `title`? Names compare ignoring case and spacing.
fn taken(conn: &Connection, item: &str, title: &str, except: Option<&str>) -> Result<bool> {
    let n: i64 = conn.query_row(
        "SELECT COUNT(*) FROM canvases WHERE item_id = ?1 AND lower(trim(title)) = lower(trim(?2)) AND id IS NOT ?3",
        params![item, title, except],
        |r| r.get(0),
    )?;
    Ok(n > 0)
}

/// "New canvas", then "New canvas 2", "New canvas 3"… whichever is free for this item.
fn free_default(conn: &Connection, item: &str) -> Result<String> {
    free_name(conn, item, DEFAULT_TITLE, None)
}

fn free_name(conn: &Connection, item: &str, base: &str, except: Option<&str>) -> Result<String> {
    if !taken(conn, item, base, except)? {
        return Ok(base.to_string());
    }
    for n in 2.. {
        let name = format!("{base} {n}");
        if !taken(conn, item, &name, except)? {
            return Ok(name);
        }
    }
    unreachable!()
}

fn check_free(conn: &Connection, item: &str, title: &str, except: &str) -> Result<()> {
    if taken(conn, item, title, Some(except))? {
        return Err(Error::Invalid(format!("Another canvas here is already called \"{title}\". Pick a different name.")));
    }
    Ok(())
}

/// One-time tidy for hubs made before names had to be unique: blank names get the default
/// and repeats get a number, oldest first.
pub fn fix_titles(conn: &Connection) -> Result<()> {
    let rows: Vec<(String, String, String)> = {
        let mut stmt = conn.prepare("SELECT id, item_id, title FROM canvases ORDER BY item_id, created_at, id")?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        rows.collect::<std::result::Result<_, _>>()?
    };
    let mut seen: std::collections::HashSet<(String, String)> = Default::default();
    for (id, item, title) in rows {
        let base = if title.trim().is_empty() { DEFAULT_TITLE.to_string() } else { title.trim().to_string() };
        let mut name = base.clone();
        let mut n = 1;
        while seen.contains(&(item.clone(), name.to_lowercase())) {
            n += 1;
            name = format!("{base} {n}");
        }
        seen.insert((item.clone(), name.to_lowercase()));
        if name != title {
            conn.execute("UPDATE canvases SET title = ?1 WHERE id = ?2", params![name, id])?;
        }
    }
    Ok(())
}

/// A new canvas starts as a draft; it only joins the item's saved canvases on Save.
pub fn create(conn: &Connection, item: &str, anchor: Option<&str>, title: &str) -> Result<CanvasInfo> {
    let anchor = anchor::validate(anchor)?;
    items::get(conn, item)?;
    let title = match title.trim() {
        "" => free_default(conn, item)?,
        t if taken(conn, item, t, None)? => return Err(Error::Invalid(format!("Another canvas here is already called \"{t}\". Pick a different name."))),
        t => t.to_string(),
    };
    let (id, ts) = (new_id(), now());
    conn.execute(
        "INSERT INTO canvases(id, item_id, anchor, title, saved, created_at, updated_at) VALUES(?1, ?2, ?3, ?4, 0, ?5, ?5)",
        params![id, item, anchor, title, ts],
    )?;
    get(conn, &id)
}

/// Drawings for an item, ordered by their pin (summary first, then video second or page), then by age.
pub fn list(conn: &Connection, item: &str) -> Result<Vec<CanvasInfo>> {
    let mut stmt = conn.prepare(&format!(
        "{SELECT} WHERE item_id = ?1 ORDER BY
           CASE WHEN anchor IS NULL THEN -1 ELSE CAST(substr(anchor, 3) AS INTEGER) END, created_at"
    ))?;
    let rows = stmt.query_map(params![item], map)?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// What the editor should open: unsaved edits if there are any, otherwise the saved drawing.
pub fn scene(conn: &Connection, id: &str) -> Result<String> {
    conn.query_row("SELECT COALESCE(draft_scene, scene) FROM canvases WHERE id = ?1", params![id], |r| r.get(0))
        .optional()?
        .ok_or_else(|| Error::NotFound(format!("canvas {id}")))
}

fn check_scene(scene: &str) -> Result<serde_json::Value> {
    if scene.len() > MAX_SCENE_BYTES {
        return Err(Error::Invalid("This drawing is too large to save. Try removing some images.".into()));
    }
    serde_json::from_str(scene).map_err(|_| Error::Invalid("The drawing couldn't be read.".into()))
}

/// Autosave: keeps the latest edits safe without changing the saved drawing.
pub fn save_draft(conn: &Connection, id: &str, scene: &str) -> Result<()> {
    check_scene(scene)?;
    let n = conn.execute("UPDATE canvases SET draft_scene = ?1, updated_at = ?2 WHERE id = ?3", params![scene, now(), id])?;
    if n == 0 {
        return Err(Error::NotFound(format!("canvas {id}")));
    }
    Ok(())
}

fn has_content(scene: &serde_json::Value) -> bool {
    scene["elements"]
        .as_array()
        .is_some_and(|els| els.iter().any(|e| e["isDeleted"].as_bool() != Some(true)))
}

/// Save: the draft becomes the canvas. A brand-new canvas must have something drawn.
pub fn commit(conn: &Connection, id: &str, title: Option<&str>) -> Result<CanvasInfo> {
    let info = get(conn, id)?;
    let scene = scene(conn, id)?;
    if !info.saved && !has_content(&check_scene(&scene)?) {
        return Err(Error::Invalid("Draw something before saving.".into()));
    }
    let title = title.map(str::trim).filter(|t| !t.is_empty()).unwrap_or(&info.title);
    check_free(conn, &info.item_id, title, id)?;
    conn.execute(
        "UPDATE canvases SET scene = ?1, draft_scene = NULL, saved = 1, title = ?2, updated_at = ?3 WHERE id = ?4",
        params![scene, title, now(), id],
    )?;
    get(conn, id)
}

/// Throw away unsaved edits. A canvas that was never saved disappears; a saved one reverts.
pub fn discard(conn: &Connection, id: &str) -> Result<()> {
    if get(conn, id)?.saved {
        conn.execute("UPDATE canvases SET draft_scene = NULL WHERE id = ?1", params![id])?;
    } else {
        delete(conn, id)?;
    }
    Ok(())
}

pub fn rename(conn: &Connection, id: &str, title: &str) -> Result<CanvasInfo> {
    let info = get(conn, id)?;
    let title = title.trim();
    if title.is_empty() {
        return Err(Error::Invalid("A canvas needs a name.".into()));
    }
    check_free(conn, &info.item_id, title, id)?;
    conn.execute("UPDATE canvases SET title = ?1 WHERE id = ?2", params![title, id])?;
    get(conn, id)
}

/// Pin a canvas to another moment or page, or make it a summary canvas with `None`.
pub fn set_anchor(conn: &Connection, id: &str, anchor: Option<&str>) -> Result<CanvasInfo> {
    let anchor = anchor::validate(anchor)?;
    get(conn, id)?;
    conn.execute("UPDATE canvases SET anchor = ?1 WHERE id = ?2", params![anchor, id])?;
    get(conn, id)
}

pub fn delete(conn: &Connection, id: &str) -> Result<()> {
    conn.execute("DELETE FROM canvases WHERE id = ?1", params![id])?;
    Ok(())
}

/// Remove blank, never-saved canvases that were left behind more than a day ago.
pub fn purge_stale_drafts(conn: &Connection) -> Result<()> {
    conn.execute(
        "DELETE FROM canvases WHERE saved = 0 AND draft_scene IS NULL AND created_at < ?1",
        params![now() - STALE_DRAFT_SECS],
    )?;
    Ok(())
}
