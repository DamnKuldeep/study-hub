//! Talks to the YouTube Data API. The key comes from the credential store and
//! is never logged or returned: errors are stripped of their URL.

use serde::Deserialize;
use studyhub_core::library::playlists::NewVideo;
use studyhub_core::youtube::parse_iso_duration;
use studyhub_core::{Error, Result};

const API: &str = "https://www.googleapis.com/youtube/v3";
const MAX_VIDEOS: usize = 2000;

#[derive(Deserialize)]
struct Page<T> {
    #[serde(default = "Vec::new")]
    items: Vec<T>,
    #[serde(rename = "nextPageToken")]
    next: Option<String>,
}
#[derive(Deserialize)]
struct Snippet {
    title: String,
}
#[derive(Deserialize)]
struct PlaylistInfo {
    snippet: Snippet,
}
#[derive(Deserialize)]
struct PlaylistEntry {
    #[serde(rename = "contentDetails")]
    details: EntryDetails,
}
#[derive(Deserialize)]
struct EntryDetails {
    #[serde(rename = "videoId")]
    video_id: String,
}
#[derive(Deserialize)]
struct VideoInfo {
    id: String,
    snippet: Snippet,
    #[serde(rename = "contentDetails")]
    details: VideoDetails,
}
#[derive(Deserialize)]
struct VideoDetails {
    duration: String,
}

fn bad(e: reqwest::Error) -> Error {
    Error::Invalid(format!("Couldn't reach YouTube: {}", e.without_url()))
}

async fn get<T: for<'de> Deserialize<'de>>(path: &str, key: &str, params: &[(&str, &str)]) -> Result<T> {
    let resp = reqwest::Client::new()
        .get(format!("{API}/{path}"))
        .query(params)
        .query(&[("key", key)])
        .send()
        .await
        .map_err(bad)?;
    match resp.status().as_u16() {
        200 => resp.json().await.map_err(bad),
        400 | 403 => Err(Error::Invalid("YouTube refused the request. Check your API key in Settings, and that its daily quota isn't used up.".into())),
        404 => Err(Error::Invalid("YouTube couldn't find that. If it's a private playlist, make it unlisted or public first.".into())),
        s => Err(Error::Invalid(format!("YouTube returned an error ({s})."))),
    }
}

/// Details (title, length) for up to many video ids, in the order given. Private or deleted ones are dropped.
pub async fn videos(key: &str, ids: &[String]) -> Result<Vec<NewVideo>> {
    let mut out = Vec::new();
    for chunk in ids.chunks(50) {
        let page: Page<VideoInfo> = get("videos", key, &[("part", "snippet,contentDetails"), ("id", &chunk.join(","))]).await?;
        for id in chunk {
            if let Some(v) = page.items.iter().find(|v| &v.id == id) {
                out.push(NewVideo { external_id: v.id.clone(), title: v.snippet.title.clone(), duration: parse_iso_duration(&v.details.duration) });
            }
        }
    }
    Ok(out)
}

pub async fn playlist_title(key: &str, id: &str) -> Result<String> {
    let page: Page<PlaylistInfo> = get("playlists", key, &[("part", "snippet"), ("id", id)]).await?;
    page.items.into_iter().next().map(|p| p.snippet.title).ok_or_else(|| Error::NotFound("that playlist".into()))
}

pub async fn playlist_videos(key: &str, id: &str) -> Result<Vec<NewVideo>> {
    let mut ids = Vec::new();
    let mut token = String::new();
    loop {
        let mut params = vec![("part", "contentDetails"), ("playlistId", id), ("maxResults", "50")];
        if !token.is_empty() {
            params.push(("pageToken", &token));
        }
        let page: Page<PlaylistEntry> = get("playlistItems", key, &params).await?;
        ids.extend(page.items.into_iter().map(|e| e.details.video_id));
        match page.next {
            Some(t) if ids.len() < MAX_VIDEOS => token = t,
            _ => break,
        }
    }
    videos(key, &ids).await
}
