//! Downloading big files politely: progress, resuming after a break, and cancelling.

use futures_util::StreamExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use studyhub_core::{Error, Result};
use tokio::io::AsyncWriteExt;

const REPORT_EVERY: Duration = Duration::from_millis(300);

fn part_path(dest: &Path) -> PathBuf {
    let mut name = dest.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    name.push(".part");
    dest.with_file_name(name)
}

fn fail(msg: impl Into<String>) -> Error {
    Error::Invalid(msg.into())
}

/// Download `url` to `dest`. A broken download continues from where it stopped next time.
/// `expected` (bytes, 0 = unknown) is checked at the end. `progress(done, total)` is called a few times a second.
pub async fn fetch(
    http: &reqwest::Client,
    url: &str,
    dest: &Path,
    expected: u64,
    cancel: &AtomicBool,
    mut progress: impl FnMut(u64, u64),
) -> Result<()> {
    if let Ok(m) = std::fs::metadata(dest) {
        if expected == 0 || m.len() == expected {
            return Ok(());
        }
    }
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let part = part_path(dest);
    let mut have = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    if expected > 0 && have > expected {
        std::fs::remove_file(&part).ok();
        have = 0;
    }

    let mut req = http.get(url);
    if have > 0 {
        req = req.header("Range", format!("bytes={have}-"));
    }
    let resp = req.send().await.map_err(|e| fail(format!("Couldn't reach the download server: {e}")))?;
    let status = resp.status();
    if status.as_u16() == 416 && have > 0 && (expected == 0 || have == expected) {
        std::fs::rename(&part, dest)?; // it had already finished
        return Ok(());
    }
    if !status.is_success() {
        return Err(fail(format!("The download server answered {status}.")));
    }
    let resumed = status.as_u16() == 206;
    if !resumed {
        have = 0; // the server sent the whole file again
    }
    let total = if expected > 0 { expected } else { resp.content_length().map(|n| n + have).unwrap_or(0) };

    let mut file = tokio::fs::OpenOptions::new().create(true).write(true).append(resumed).truncate(!resumed).open(&part).await?;
    let mut done = have;
    let mut last = Instant::now();
    let mut stream = resp.bytes_stream();
    progress(done, total);
    while let Some(chunk) = stream.next().await {
        if cancel.load(Ordering::Relaxed) {
            file.flush().await.ok();
            return Err(fail("Download cancelled."));
        }
        let chunk = chunk.map_err(|e| fail(format!("The download was interrupted: {e}. Try again to continue.")))?;
        file.write_all(&chunk).await?;
        done += chunk.len() as u64;
        if last.elapsed() >= REPORT_EVERY {
            progress(done, total);
            last = Instant::now();
        }
    }
    file.flush().await?;
    drop(file);
    if expected > 0 && done != expected {
        return Err(fail(format!("The download is incomplete ({done} of {expected} bytes). Try again to continue.")));
    }
    std::fs::rename(&part, dest)?;
    progress(done, total.max(done));
    Ok(())
}

/// Unpack a .zip or .tar.gz into a folder.
pub fn extract(archive: &Path, into: &Path) -> Result<()> {
    std::fs::create_dir_all(into)?;
    let name = archive.to_string_lossy().to_lowercase();
    let file = std::fs::File::open(archive)?;
    if name.ends_with(".zip") {
        zip::ZipArchive::new(file).map_err(|e| fail(format!("The download is damaged: {e}")))?.extract(into).map_err(|e| fail(format!("Couldn't unpack the download: {e}")))?;
    } else {
        tar::Archive::new(flate2::read::GzDecoder::new(file)).unpack(into).map_err(|e| fail(format!("Couldn't unpack the download: {e}")))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// A tiny server that serves `body`, honouring Range requests.
    fn serve(body: Vec<u8>, requests: usize) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for _ in 0..requests {
                let (mut s, _) = listener.accept().unwrap();
                let mut buf = [0u8; 2048];
                let n = s.read(&mut buf).unwrap();
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let start = req.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("range: bytes=").map(|r| r.trim_end_matches('-').parse::<usize>().unwrap())).unwrap_or(0);
                let (status, extra, part) = if start > 0 {
                    ("206 Partial Content", format!("Content-Range: bytes {start}-{}/{}\r\n", body.len() - 1, body.len()), &body[start..])
                } else {
                    ("200 OK", String::new(), &body[..])
                };
                let head = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\n{extra}Connection: close\r\n\r\n", part.len());
                s.write_all(head.as_bytes()).unwrap();
                s.write_all(part).unwrap();
            }
        });
        format!("http://{addr}/file.bin")
    }

    #[tokio::test]
    async fn downloads_resumes_and_checks_the_size() {
        let body: Vec<u8> = (0..200_000u32).map(|i| (i % 253) as u8).collect();
        let dir = std::env::temp_dir().join(format!("dl-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let dest = dir.join("file.bin");
        let http = reqwest::Client::new();
        let never = AtomicBool::new(false);
        let url = serve(body.clone(), 3);

        // A previous attempt left the first 70,000 bytes behind: only the rest is fetched.
        std::fs::write(part_path(&dest), &body[..70_000]).unwrap();
        let mut last = (0, 0);
        fetch(&http, &url, &dest, body.len() as u64, &never, |d, t| last = (d, t)).await.unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), body);
        assert_eq!(last, (200_000, 200_000));
        assert!(!part_path(&dest).exists());

        // Already complete: nothing is requested again.
        fetch(&http, &url, &dest, body.len() as u64, &never, |_, _| {}).await.unwrap();

        // A wrong expected size is reported, and the file isn't kept as complete.
        let other = dir.join("other.bin");
        let err = fetch(&http, &url, &other, 123, &never, |_, _| {}).await.unwrap_err();
        assert!(err.to_string().contains("incomplete"), "{err}");
        assert!(!other.exists());

        // Cancelling stops early and keeps the part for later.
        let url2 = serve(body.clone(), 1);
        let cancel = AtomicBool::new(true);
        let third = dir.join("third.bin");
        assert!(fetch(&http, &url2, &third, body.len() as u64, &cancel, |_, _| {}).await.is_err());
        assert!(!third.exists());
        std::fs::remove_dir_all(dir).ok();
    }
}
