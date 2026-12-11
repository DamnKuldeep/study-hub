//! A backup is one .zip holding everything the library is made of: the database (folders, notes, highlights,
//! canvases, playlists, progress, chats, the search index) and every stored file. API keys are not in it; they
//! live in the operating system's credential store and are typed in again after a restore.

use crate::{db, util::{new_id, now}, Error, Result};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter};
use std::path::{Component, Path, PathBuf};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};

const MANIFEST: &str = "studyhub-backup.json";
const DATABASE: &str = "library.db";
const FORMAT: &str = "studyhub-backup";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub format: String,
    pub created: i64,
    pub items: i64,
    pub files: i64,
    pub bytes: i64,
    /// The database version the backup was made with.
    pub schema: i64,
}

/// File types that are already compressed; storing them as they are is faster and no bigger.
fn already_packed(name: &str) -> bool {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    matches!(ext.as_str(), "pdf" | "png" | "jpg" | "jpeg" | "webp" | "gif" | "mp3" | "m4a" | "mp4" | "mkv" | "webm" | "zip" | "docx" | "pptx" | "xlsx" | "epub")
}

fn list_files(dir: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    if !dir.is_dir() {
        return Ok(());
    }
    for e in fs::read_dir(dir)? {
        let p = e?.path();
        if p.is_dir() { list_files(&p, out)? } else { out.push(p) }
    }
    Ok(())
}

/// A consistent copy of the database, taken quickly. The slow part (packing every file) is `Prepared::write`,
/// which doesn't touch the open database, so the app stays usable meanwhile: stored files never change.
pub struct Prepared {
    dir: PathBuf,
    snapshot: PathBuf,
    items: i64,
    schema: i64,
}

pub fn prepare(conn: &Connection, dir: &Path) -> Result<Prepared> {
    let tmp = dir.join("tmp");
    fs::create_dir_all(&tmp)?;
    let snapshot = tmp.join(format!("backup-{}.db", new_id()));
    conn.execute("VACUUM INTO ?1", [snapshot.to_string_lossy().as_ref()])?;
    Ok(Prepared {
        dir: dir.to_path_buf(),
        snapshot,
        items: conn.query_row("SELECT COUNT(*) FROM items", [], |r| r.get(0))?,
        schema: conn.query_row("PRAGMA user_version", [], |r| r.get(0))?,
    })
}

impl Prepared {
    pub fn write(self, dest: &Path) -> Result<Manifest> {
        let result = write_zip(&self, dest);
        fs::remove_file(&self.snapshot).ok();
        if result.is_err() {
            fs::remove_file(dest).ok(); // never leave half a backup that looks finished
        }
        result
    }
}

fn write_zip(p: &Prepared, dest: &Path) -> Result<Manifest> {
    let dir = &p.dir;
    let mut files = Vec::new();
    list_files(&dir.join("files"), &mut files)?;
    let bytes: u64 = files.iter().filter_map(|p| fs::metadata(p).ok()).map(|m| m.len()).sum();
    let manifest = Manifest { format: FORMAT.into(), created: now(), items: p.items, files: files.len() as i64, bytes: bytes as i64, schema: p.schema };

    let mut zip = ZipWriter::new(BufWriter::new(File::create(dest)?));
    let packed = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated).large_file(true);
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored).large_file(true);

    zip.start_file(MANIFEST, packed).map_err(zip_err)?;
    serde_json::to_writer(&mut zip, &manifest).map_err(|e| Error::Invalid(e.to_string()))?;

    zip.start_file(DATABASE, packed).map_err(zip_err)?;
    io::copy(&mut File::open(&p.snapshot)?, &mut zip)?;

    for path in &files {
        let rel = path.strip_prefix(dir).map_err(|_| Error::Invalid("A stored file is outside the library folder.".into()))?;
        let name = rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/");
        zip.start_file(&name, if already_packed(&name) { stored } else { packed }).map_err(zip_err)?;
        io::copy(&mut BufReader::new(File::open(path)?), &mut zip)?;
    }
    zip.finish().map_err(zip_err)?.into_inner().map_err(|e| Error::Io(e.into_error()))?;
    Ok(manifest)
}

fn zip_err(e: zip::result::ZipError) -> Error {
    Error::Invalid(format!("The backup file couldn't be read or written: {e}"))
}

/// What a backup file contains, without unpacking it. Fails if it isn't a Study Hub backup.
pub fn inspect(zip_path: &Path) -> Result<Manifest> {
    let mut zip = ZipArchive::new(BufReader::new(File::open(zip_path)?)).map_err(|_| not_a_backup())?;
    let entry = zip.by_name(MANIFEST).map_err(|_| not_a_backup())?;
    let manifest: Manifest = serde_json::from_reader(entry).map_err(|_| not_a_backup())?;
    if manifest.format != FORMAT {
        return Err(not_a_backup());
    }
    Ok(manifest)
}

fn not_a_backup() -> Error {
    Error::Invalid("That isn't a Study Hub backup. Choose a .zip made with \"Download a backup\".".into())
}

/// An entry may only be the database, the manifest, or a file under `files/`, and never climb out of the folder.
fn safe_target(name: &str) -> Option<PathBuf> {
    let path = Path::new(name);
    let mut parts = path.components();
    let first = match parts.next()? {
        Component::Normal(p) => p.to_string_lossy().into_owned(),
        _ => return None,
    };
    let ok = match first.as_str() {
        MANIFEST | DATABASE => path.components().count() == 1,
        "files" => path.components().count() >= 2,
        _ => false,
    };
    (ok && path.components().all(|c| matches!(c, Component::Normal(_)))).then(|| path.to_path_buf())
}

/// Put a backup into the library folder `dir`. Nothing is overwritten or deleted: whatever was there is moved to a
/// "before-restore-…" folder inside it. The database must not be open while this runs.
/// Returns the folder the old data was moved to, if there was any.
pub fn restore(zip_path: &Path, dir: &Path) -> Result<Option<PathBuf>> {
    let manifest = inspect(zip_path)?;
    if manifest.schema > db::migrate::LATEST {
        return Err(Error::Invalid("This backup was made by a newer version of Study Hub. Update the app and try again.".into()));
    }
    fs::create_dir_all(dir)?;
    let incoming = dir.join(format!("restore-{}", new_id()));
    fs::create_dir_all(&incoming)?;

    let unpack = || -> Result<()> {
        let mut zip = ZipArchive::new(BufReader::new(File::open(zip_path)?)).map_err(zip_err)?;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(zip_err)?;
            if entry.is_dir() {
                continue;
            }
            let Some(rel) = safe_target(entry.name()) else {
                return Err(Error::Invalid(format!("The backup contains an unexpected file (\"{}\"), so it wasn't used.", entry.name())));
            };
            let target = incoming.join(rel);
            fs::create_dir_all(target.parent().expect("target has a parent"))?;
            io::copy(&mut entry, &mut BufWriter::new(File::create(&target)?))?;
        }
        if !incoming.join(DATABASE).is_file() {
            return Err(Error::Invalid("The backup has no library in it.".into()));
        }
        // Opening it also brings an older backup up to date; a newer one fails here, before anything is replaced.
        let check = db::open(&incoming.join(DATABASE)).map_err(|_| Error::Invalid("The backup's library couldn't be opened. It may be damaged, or made by a newer version of Study Hub.".into()))?;
        let quick: String = check.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
        if quick != "ok" {
            return Err(Error::Invalid("The backup's library is damaged, so it wasn't used.".into()));
        }
        drop(check);
        Ok(())
    };
    if let Err(e) = unpack() {
        fs::remove_dir_all(&incoming).ok();
        return Err(e);
    }

    // Swap: old data aside, new data in. If the second step fails, the first is undone.
    let mut moved_to = None;
    let live: Vec<&str> = [DATABASE, "library.db-wal", "library.db-shm", "files"].into_iter().filter(|n| dir.join(n).exists()).collect();
    if !live.is_empty() {
        let aside = dir.join(format!("before-restore-{}", now()));
        fs::create_dir_all(&aside)?;
        for n in &live {
            fs::rename(dir.join(n), aside.join(n))?;
        }
        moved_to = Some(aside);
    }
    let put_in = || -> Result<()> {
        fs::rename(incoming.join(DATABASE), dir.join(DATABASE))?;
        if incoming.join("files").exists() {
            fs::rename(incoming.join("files"), dir.join("files"))?;
        }
        Ok(())
    };
    if let Err(e) = put_in() {
        if let Some(aside) = &moved_to {
            fs::remove_file(dir.join(DATABASE)).ok();
            for n in &live {
                fs::rename(aside.join(n), dir.join(n)).ok();
            }
        }
        fs::remove_dir_all(&incoming).ok();
        return Err(e);
    }
    fs::remove_dir_all(&incoming).ok();
    Ok(moved_to)
}

#[derive(Debug, Clone, Serialize)]
pub struct Storage {
    /// Imported files (PDFs, scans, thumbnails, pages).
    pub files: i64,
    /// Everything typed or drawn, transcripts and the text search.
    pub library: i64,
    /// The meaning-based search index, which the app can rebuild.
    pub index: i64,
}

pub fn storage(conn: &Connection, dir: &Path) -> Result<Storage> {
    let files: i64 = conn.query_row("SELECT COALESCE(SUM(size), 0) FROM blobs", [], |r| r.get(0))?;
    let index: i64 = conn.query_row("SELECT COALESCE(SUM(LENGTH(vec)), 0) FROM chunk_vecs", [], |r| r.get(0))?;
    let db_size = fs::metadata(dir.join(DATABASE)).map(|m| m.len() as i64).unwrap_or(0);
    Ok(Storage { files, library: (db_size - index).max(0), index })
}
