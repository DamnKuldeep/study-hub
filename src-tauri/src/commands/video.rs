//! YouTube import, watch progress and notes.

use crate::commands::settings::secret;
use crate::state::AppState;
use crate::youtube;
use serde::{Deserialize, Serialize};
use studyhub_core::library::playlists::{NewPlaylist, NewVideo};
use studyhub_core::model::{Item, Note};
use studyhub_core::youtube::{parse_link, Link};
use studyhub_core::{Error, Result};
use tauri::State;

fn api_key() -> Result<String> {
    secret("youtube_api_key")?.ok_or_else(|| Error::Invalid("Add your YouTube API key in Settings first.".into()))
}

/// One video as shown in the "choose videos" list.
#[derive(Serialize, Deserialize, Clone)]
pub struct VideoDto {
    pub external_id: String,
    pub title: String,
    pub duration: i64,
}

impl From<NewVideo> for VideoDto {
    fn from(v: NewVideo) -> Self {
        VideoDto { external_id: v.external_id, title: v.title, duration: v.duration }
    }
}
impl From<VideoDto> for NewVideo {
    fn from(v: VideoDto) -> Self {
        NewVideo { external_id: v.external_id, title: v.title, duration: v.duration }
    }
}

#[derive(Serialize)]
pub struct YoutubePreview {
    /// "video" or "playlist".
    pub kind: &'static str,
    pub title: String,
    pub videos: Vec<VideoDto>,
}

/// Look at a link before importing it. A playlist comes back with its videos so the user can choose which to add.
#[tauri::command]
pub async fn preview_youtube(url: String) -> Result<YoutubePreview> {
    match parse_link(&url).ok_or_else(|| Error::Invalid("That doesn't look like a YouTube video or playlist link.".into()))? {
        Link::Video(_) => Ok(YoutubePreview { kind: "video", title: String::new(), videos: vec![] }),
        Link::Playlist(id) => {
            let key = api_key()?;
            let title = youtube::playlist_title(&key, &id).await?;
            let videos = youtube::playlist_videos(&key, &id).await?;
            if videos.is_empty() {
                return Err(Error::Invalid("That playlist has no public videos.".into()));
            }
            Ok(YoutubePreview { kind: "playlist", title, videos: videos.into_iter().map(Into::into).collect() })
        }
    }
}

/// Import a video, or a playlist. For a playlist, `only` lists the YouTube ids to add; the rest are remembered as left out.
#[tauri::command]
pub async fn import_youtube(s: State<'_, AppState>, folder: Option<String>, url: String, only: Option<Vec<String>>) -> Result<Item> {
    let link = parse_link(&url).ok_or_else(|| Error::Invalid("That doesn't look like a YouTube video or playlist link.".into()))?;
    let key = api_key()?;
    match link {
        Link::Playlist(id) => {
            let title = youtube::playlist_title(&key, &id).await?;
            let all = youtube::playlist_videos(&key, &id).await?;
            if all.is_empty() {
                return Err(Error::Invalid("That playlist has no public videos.".into()));
            }
            let (chosen, left): (Vec<_>, Vec<_>) = match &only {
                Some(ids) => all.into_iter().partition(|v| ids.contains(&v.external_id)),
                None => (all, vec![]),
            };
            if chosen.is_empty() {
                return Err(Error::Invalid("Choose at least one video to add.".into()));
            }
            let left: Vec<String> = left.into_iter().map(|v| v.external_id).collect();
            let playlist = NewPlaylist { url: format!("https://www.youtube.com/playlist?list={id}"), external_id: id, title, videos: chosen };
            s.with_hub(|h| {
                let item = h.add_playlist(folder.as_deref(), &playlist)?;
                h.skip_videos(&item.id, &left)?;
                Ok(item)
            })
        }
        Link::Video(id) => {
            let video = youtube::videos(&key, &[id.clone()]).await?.into_iter().next().ok_or_else(|| Error::NotFound("that video".into()))?;
            s.with_hub(|h| h.add_video(folder.as_deref(), &format!("https://www.youtube.com/watch?v={id}"), &video))
        }
    }
}

#[derive(Serialize)]
pub struct Candidates {
    /// In the playlist on YouTube, not added and not left out before.
    pub fresh: Vec<VideoDto>,
    /// Left out earlier (or removed) and still in the playlist on YouTube.
    pub skipped: Vec<VideoDto>,
}

/// Ask YouTube what the playlist holds now and sort what isn't in the app into "new" and "left out earlier".
#[tauri::command]
pub async fn playlist_candidates(s: State<'_, AppState>, id: String) -> Result<Candidates> {
    let pl = s.with_hub(|h| h.item(&id))?;
    let external = pl.external_id.ok_or_else(|| Error::Invalid("This isn't a YouTube playlist.".into()))?;
    let online = youtube::playlist_videos(&api_key()?, &external).await?;
    let (known, skipped) = s.with_hub(|h| Ok((h.playlist_known(&id)?, h.playlist_skipped(&id)?)))?;
    let mut out = Candidates { fresh: vec![], skipped: vec![] };
    for v in online {
        if known.contains(&v.external_id) && !skipped.contains(&v.external_id) {
            continue;
        }
        if skipped.contains(&v.external_id) {
            out.skipped.push(v.into());
        } else {
            out.fresh.push(v.into());
        }
    }
    Ok(out)
}

/// Add the chosen videos to a playlist; `leave_out` are remembered so they aren't offered as new again.
#[tauri::command]
pub fn playlist_add(s: State<AppState>, id: String, add: Vec<VideoDto>, leave_out: Vec<String>) -> Result<usize> {
    let add: Vec<NewVideo> = add.into_iter().map(Into::into).collect();
    s.with_hub(|h| h.add_chosen_videos(&id, &add, &leave_out))
}

/// Take a video out of its playlist (it goes to the trash and isn't offered again as new).
#[tauri::command]
pub fn remove_playlist_video(s: State<AppState>, id: String) -> Result<()> {
    s.with_hub(|h| h.remove_playlist_video(&id))
}

#[tauri::command]
pub fn get_item(s: State<AppState>, id: String) -> Result<Item> {
    s.with_hub(|h| h.item(&id))
}

#[tauri::command]
pub fn playlist_videos(s: State<AppState>, id: String) -> Result<Vec<Item>> {
    s.with_hub(|h| h.playlist_videos(&id))
}

#[tauri::command]
pub fn save_progress(s: State<AppState>, id: String, seconds: i64, duration: Option<i64>) -> Result<Item> {
    s.with_hub(|h| h.save_progress(&id, seconds, duration))
}

/// For documents: the page you have finished reading up to.
#[tauri::command]
pub fn set_read_to(s: State<AppState>, id: String, page: i64) -> Result<Item> {
    s.with_hub(|h| h.set_read_to(&id, page))
}

#[tauri::command]
pub fn list_notes(s: State<AppState>, item: String) -> Result<Vec<Note>> {
    s.with_hub(|h| h.notes(&item))
}

#[tauri::command]
pub fn add_note(s: State<AppState>, item: String, anchor: Option<String>, body: String) -> Result<Note> {
    s.with_hub(|h| h.add_note(&item, anchor.as_deref(), &body))
}

#[tauri::command]
pub fn update_note(s: State<AppState>, id: String, body: String) -> Result<Note> {
    s.with_hub(|h| h.update_note(&id, &body))
}

#[tauri::command]
pub fn set_note_anchor(s: State<AppState>, id: String, anchor: Option<String>) -> Result<Note> {
    s.with_hub(|h| h.set_note_anchor(&id, anchor.as_deref()))
}

#[tauri::command]
pub fn delete_note(s: State<AppState>, id: String) -> Result<()> {
    s.with_hub(|h| h.delete_note(&id))
}
