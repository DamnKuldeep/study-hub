//! Downloads YouTube thumbnails into the vault. No API key is needed: thumbnails live at a public address.

use crate::state::AppState;
use studyhub_core::Result;
use tauri::State;

const BATCH: i64 = 300;
const PARALLEL: usize = 6;

async fn download(video_id: String) -> Option<Vec<u8>> {
    // Ids are 11 characters of letters, digits, '-' and '_'; anything else isn't worth a request.
    if video_id.is_empty() || video_id.len() > 20 || !video_id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return None;
    }
    let resp = reqwest::get(format!("https://i.ytimg.com/vi/{video_id}/mqdefault.jpg")).await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    resp.bytes().await.ok().map(|b| b.to_vec())
}

/// Fetch thumbnails for videos that don't have one yet. Failures (offline, deleted video) are
/// skipped quietly and tried again next time. Returns how many pictures were saved.
#[tauri::command]
pub async fn fetch_thumbnails(s: State<'_, AppState>) -> Result<usize> {
    let todo = s.with_hub(|h| h.missing_thumbnails(BATCH))?;
    let mut saved = 0;
    for chunk in todo.chunks(PARALLEL) {
        let jobs: Vec<_> = chunk
            .iter()
            .map(|(item, vid)| {
                let (item, vid) = (item.clone(), vid.clone());
                tauri::async_runtime::spawn(async move { (item, download(vid).await) })
            })
            .collect();
        for job in jobs {
            if let Ok((item, Some(bytes))) = job.await {
                if s.with_hub(|h| h.set_thumbnail(&item, &bytes)).is_ok() {
                    saved += 1;
                }
            }
        }
    }
    Ok(saved)
}
