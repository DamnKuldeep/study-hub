//! Serves stored files to the viewers at vault://localhost/<hash>.<ext>.
//! Only files inside the vault can be reached: the hash must be 64 hex characters.

use crate::state::AppState;
use tauri::http::{Response, StatusCode};
use tauri::{Manager, UriSchemeContext, Wry};

fn mime(ext: &str) -> &'static str {
    match ext {
        "pdf" => "application/pdf",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "html" | "htm" => "text/html; charset=utf-8",
        "md" | "txt" | "json" | "csv" => "text/plain; charset=utf-8",
        "mp4" | "m4v" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "ogv" => "video/ogg",
        "avi" => "video/x-msvideo",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "m4a" => "audio/mp4",
        "ogg" | "opus" => "audio/ogg",
        "flac" => "audio/flac",
        "aac" => "audio/aac",
        _ => "application/octet-stream",
    }
}

fn reply(status: StatusCode, body: Vec<u8>, content_type: &str) -> Response<Vec<u8>> {
    Response::builder()
        .status(status)
        .header("Content-Type", content_type)
        .header("Access-Control-Allow-Origin", "*")
        .body(body)
        .unwrap()
}

pub fn handle(ctx: UriSchemeContext<'_, Wry>, req: tauri::http::Request<Vec<u8>>) -> Response<Vec<u8>> {
    let name = req.uri().path().trim_start_matches('/');
    let (hash, ext) = name.split_once('.').unwrap_or((name, ""));
    let valid = hash.len() == 64
        && hash.chars().all(|c| c.is_ascii_hexdigit())
        && ext.chars().all(|c| c.is_ascii_alphanumeric())
        && ext.len() <= 12;
    if !valid {
        return reply(StatusCode::BAD_REQUEST, Vec::new(), "text/plain");
    }
    let state = ctx.app_handle().state::<AppState>();
    let path = state.with_hub(|h| Ok(h.blob_path(hash, (!ext.is_empty()).then_some(ext))));
    let Ok(path) = path else { return reply(StatusCode::NOT_FOUND, Vec::new(), "text/plain") };
    let content_type = mime(&ext.to_ascii_lowercase());
    match read_range(&path, req.headers().get("range").and_then(|v| v.to_str().ok())) {
        Some(Served::Whole(bytes)) => reply(StatusCode::OK, bytes, content_type),
        Some(Served::Part { bytes, start, end, total }) => Response::builder()
            .status(StatusCode::PARTIAL_CONTENT)
            .header("Content-Type", content_type)
            .header("Accept-Ranges", "bytes")
            .header("Content-Range", format!("bytes {start}-{end}/{total}"))
            .header("Access-Control-Allow-Origin", "*")
            .body(bytes)
            .unwrap(),
        None => reply(StatusCode::NOT_FOUND, Vec::new(), "text/plain"),
    }
}

enum Served {
    Whole(Vec<u8>),
    Part { bytes: Vec<u8>, start: u64, end: u64, total: u64 },
}

/// The most one answer carries. Players ask for more as they need it, which keeps big videos out of memory.
const CHUNK: u64 = 4 * 1024 * 1024;

fn read_range(path: &std::path::Path, header: Option<&str>) -> Option<Served> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(path).ok()?;
    let total = file.metadata().ok()?.len();
    let Some(spec) = header.and_then(|h| h.strip_prefix("bytes=")) else {
        let mut bytes = Vec::with_capacity(total as usize);
        file.read_to_end(&mut bytes).ok()?;
        return Some(Served::Whole(bytes));
    };
    let (from, to) = spec.split(',').next()?.split_once('-')?;
    let (start, end) = if from.is_empty() {
        // "bytes=-500": the last 500 bytes
        let n: u64 = to.trim().parse().ok()?;
        (total.saturating_sub(n), total.saturating_sub(1))
    } else {
        let start: u64 = from.trim().parse().ok()?;
        let end = to.trim().parse::<u64>().unwrap_or(u64::MAX);
        (start, end.min(total.saturating_sub(1)))
    };
    if total == 0 || start > end || start >= total {
        return None;
    }
    let end = end.min(start + CHUNK - 1);
    let mut bytes = vec![0u8; (end - start + 1) as usize];
    file.seek(SeekFrom::Start(start)).ok()?;
    file.read_exact(&mut bytes).ok()?;
    Some(Served::Part { bytes, start, end, total })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(len: usize) -> (std::path::PathBuf, Vec<u8>) {
        let data: Vec<u8> = (0..len).map(|i| (i % 251) as u8).collect();
        let p = std::env::temp_dir().join(format!("range-test-{}-{len}", std::process::id()));
        std::fs::write(&p, &data).unwrap();
        (p, data)
    }

    #[test]
    fn ranges_are_sliced_clamped_and_chunked() {
        let (p, data) = file(10_000_000);
        let part = |h| match read_range(&p, h) { Some(Served::Part { bytes, start, end, total }) => (bytes, start, end, total), _ => panic!("not a part") };
        let (b, s, e, t) = part(Some("bytes=10-19"));
        assert_eq!((b.as_slice(), s, e, t), (&data[10..20], 10, 19, 10_000_000));
        // Open-ended ranges are answered in chunks so a video never loads whole.
        let (b, s, e, _) = part(Some("bytes=0-"));
        assert_eq!((b.len() as u64, s, e), (CHUNK, 0, CHUNK - 1));
        assert_eq!(part(Some("bytes=9999990-99999999")).2, 9_999_999);
        let (b, s, _, _) = part(Some("bytes=-5"));
        assert_eq!((b.as_slice(), s), (&data[data.len() - 5..], 9_999_995));
        assert!(read_range(&p, Some("bytes=20000000-")).is_none());
        assert!(matches!(read_range(&p, None), Some(Served::Whole(w)) if w.len() == data.len()));
        std::fs::remove_file(p).ok();
    }
}
