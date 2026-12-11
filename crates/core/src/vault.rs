//! The vault is the app's own file store. Imported files are copied here and
//! addressed by content hash, so deleting the original on disk changes nothing
//! and the same file is never stored twice.

use crate::{util::new_id, Result};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct StoredBlob {
    pub hash: String,
    pub size: i64,
    pub ext: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Vault {
    root: PathBuf,
}

impl Vault {
    pub fn new(root: &Path) -> Result<Self> {
        fs::create_dir_all(root.join("files"))?;
        fs::create_dir_all(root.join("tmp"))?;
        Ok(Self { root: root.to_path_buf() })
    }

    pub fn blob_path(&self, hash: &str, ext: Option<&str>) -> PathBuf {
        let name = match ext {
            Some(e) if !e.is_empty() => format!("{hash}.{e}"),
            _ => hash.to_string(),
        };
        self.root.join("files").join(&hash[..2]).join(name)
    }

    /// Copy `src` into the vault, hashing while copying.
    pub fn store_file(&self, src: &Path) -> Result<StoredBlob> {
        let ext = src.extension().map(|e| e.to_string_lossy().to_lowercase());
        let tmp = self.root.join("tmp").join(new_id());
        let (hash, size) = copy_and_hash(src, &tmp)?;
        let dest = self.blob_path(&hash, ext.as_deref());
        if dest.exists() {
            fs::remove_file(&tmp)?;
        } else {
            fs::create_dir_all(dest.parent().expect("blob path has a parent"))?;
            fs::rename(&tmp, &dest)?;
        }
        Ok(StoredBlob { hash, size, ext })
    }

    /// Store bytes that didn't come from a file on disk (e.g. a downloaded thumbnail).
    pub fn store_bytes(&self, bytes: &[u8], ext: &str) -> Result<StoredBlob> {
        let hash = hex::encode(Sha256::digest(bytes));
        let dest = self.blob_path(&hash, Some(ext));
        if !dest.exists() {
            let tmp = self.root.join("tmp").join(new_id());
            fs::write(&tmp, bytes)?;
            fs::create_dir_all(dest.parent().expect("blob path has a parent"))?;
            fs::rename(&tmp, &dest)?;
        }
        Ok(StoredBlob { hash, size: bytes.len() as i64, ext: Some(ext.to_string()) })
    }

    pub fn remove_blob(&self, hash: &str, ext: Option<&str>) -> Result<()> {
        let path = self.blob_path(hash, ext);
        if path.exists() {
            fs::remove_file(path)?;
        }
        Ok(())
    }
}

fn copy_and_hash(src: &Path, tmp: &Path) -> Result<(String, i64)> {
    let mut input = File::open(src)?;
    let mut output = File::create(tmp)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut size = 0i64;
    loop {
        let n = input.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        output.write_all(&buf[..n])?;
        size += n as i64;
    }
    output.flush()?;
    Ok((hex::encode(hasher.finalize()), size))
}
