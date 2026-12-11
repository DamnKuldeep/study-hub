//! Forward-only migrations tracked with SQLite's `user_version`.
//! To change the schema, append a new .sql file; never edit an old one.

use crate::Result;
use rusqlite::Connection;

const MIGRATIONS: &[&str] = &[
    include_str!("migrations/0001_init.sql"),
    include_str!("migrations/0002_playlists_progress.sql"),
    include_str!("migrations/0003_canvases.sql"),
    include_str!("migrations/0004_canvas_drafts.sql"),
    include_str!("migrations/0005_thumbnails.sql"),
    include_str!("migrations/0006_annotations.sql"),
    include_str!("migrations/0007_read_to.sql"),
    include_str!("migrations/0008_search.sql"),
    include_str!("migrations/0009_activity.sql"),
    include_str!("migrations/0010_drop_activity.sql"),
    include_str!("migrations/0011_media_kind.sql"),
    include_str!("migrations/0012_knowledge.sql"),
    include_str!("migrations/0013_chats.sql"),
    include_str!("migrations/0014_studio.sql"),
    include_str!("migrations/0015_transcripts.sql"),
    include_str!("migrations/0016_studio_notes.sql"),
    include_str!("migrations/0017_web_cache.sql"),
    include_str!("migrations/0018_drop_studio.sql"),
    include_str!("migrations/0019_scans.sql"),
    include_str!("migrations/0020_playlist_skipped.sql"),
];

/// The database version this build of the app understands.
pub const LATEST: i64 = MIGRATIONS.len() as i64;

pub fn run(conn: &Connection) -> Result<()> {
    let current: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(current as usize) {
        let tx = conn.unchecked_transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (i + 1) as i64)?;
        tx.commit()?;
    }
    Ok(())
}
