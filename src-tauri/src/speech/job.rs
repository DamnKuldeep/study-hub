//! One transcription from start to finish: captions first, or the audio listened to, and then everything temporary deleted.

use super::{captions, proc, whisper, Scratch, Speech};
use crate::commands::ai::Ai;
use crate::state::AppState;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use studyhub_core::library::transcripts::{Segment, Transcript};
use studyhub_core::{Error, Result};
use tauri::{AppHandle, Emitter, Manager};
use tokio::process::Command;

fn fail(msg: impl Into<String>) -> Error {
    Error::Invalid(msg.into())
}

#[derive(Clone, Serialize)]
struct Progress {
    item: String,
    text: String,
    pct: Option<u32>,
}

/// What the screen shows while a job runs.
fn say(app: &AppHandle, item: &str, text: &str, pct: Option<u32>) {
    let _ = app.emit("transcript-progress", Progress { item: item.into(), text: text.into(), pct });
}

struct Target {
    title: String,
    /// A YouTube page to take captions or audio from.
    url: Option<String>,
    /// The YouTube id of that video, to be sure what comes back belongs to it.
    video_id: Option<String>,
    /// A recording stored in the library.
    file: Option<PathBuf>,
}

fn target(app: &AppHandle, id: &str) -> Result<Target> {
    app.state::<AppState>().with_hub(|h| {
        let item = h.item(id)?;
        // The address of one video, never `source`: for a video inside a playlist that is the playlist's address,
        // and the downloader would take the playlist's first video instead.
        let url = (item.kind == "video").then(|| item.external_id.as_ref().map(|v| format!("https://www.youtube.com/watch?v={v}")).or_else(|| item.source.clone())).flatten();
        let file = (item.kind == "media").then(|| h.file_path(&item)).flatten();
        if url.is_none() && file.is_none() {
            return Err(fail("Only videos and recordings can be transcribed."));
        }
        let video_id = item.external_id.filter(|_| item.kind == "video");
        Ok(Target { title: item.title, url, video_id, file })
    })
}

fn saved(app: &AppHandle, item: &str, source: &str, segments: &[Segment]) -> Result<Transcript> {
    let t = app.state::<AppState>().with_hub(|h| h.save_transcript(item, source, "en", segments))?;
    let _ = app.emit("transcript-changed", item.to_string());
    Ok(t)
}

fn ytdlp(speech: &Speech) -> Result<Command> {
    let bin = speech.tools.ytdlp().ok_or_else(|| fail("The video downloader isn't installed yet. Install it in Settings → Transcription."))?;
    let mut cmd = Command::new(bin);
    cmd.args(["--no-cache-dir", "--no-playlist", "--no-warnings"]);
    // YouTube needs a JavaScript runtime to be read; use one that is already here.
    if super::tools::on_path("node").is_some() {
        cmd.args(["--js-runtimes", "node"]);
    }
    Ok(cmd)
}

/// Captions for a YouTube video: the uploader's own if there are any, otherwise the automatic ones.
/// Ok(None) when the video has no captions at all.
pub async fn captions(app: &AppHandle, item: &str, cancel: &AtomicBool) -> Result<Option<Transcript>> {
    let speech = app.state::<Speech>();
    let t = target(app, item)?;
    let Some(url) = t.url else { return Ok(None) }; // a stored recording has no captions to fetch
    let scratch = Scratch::new(&speech.tmp)?;
    for (source, flag) in [("captions", "--write-subs"), ("auto-captions", "--write-auto-subs")] {
        say(app, item, if source == "captions" { "Looking for captions…" } else { "Looking for automatic captions…" }, None);
        let mut cmd = ytdlp(&speech)?;
        cmd.args(["--skip-download", flag, "--sub-langs", "en.*,en", "--sub-format", "json3", "-o"]).arg(scratch.0.join("%(id)s.%(ext)s")).arg(&url);
        proc::run(cmd, cancel, |_| {}).await.map_err(|e| fail(format!("Couldn't reach YouTube for captions: {e}")))?;
        if let Some(segments) = read_captions(&scratch.0, t.video_id.as_deref()) {
            return saved(app, item, source, &segments).map(Some);
        }
    }
    Ok(None)
}

/// The best caption file in a folder, read; the plainest language code wins ("en" before "en-orig").
/// Only files named for `video_id` count, so captions of some other video are never saved as this one's.
fn read_captions(dir: &Path, video_id: Option<&str>) -> Option<Vec<Segment>> {
    let mine = |p: &PathBuf| video_id.is_none_or(|id| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(&format!("{id}."))));
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json3") && mine(p)).collect();
    files.sort_by_key(|p| p.as_os_str().len());
    files.into_iter().find_map(|f| Some(captions::parse_json3(&std::fs::read_to_string(f).ok()?)).filter(|s| !s.is_empty()))
}

/// Listen to the audio and write the words down. Slow on purpose-built hardware only; runs on the processor.
pub async fn speech(app: &AppHandle, item: &str, cancel: &AtomicBool) -> Result<Transcript> {
    let speech = app.state::<Speech>();
    let _one_at_a_time = speech.busy.lock().await;
    let t = target(app, item)?;
    let ffmpeg = speech.tools.ffmpeg().ok_or_else(|| fail("The audio converter (ffmpeg) isn't installed yet. Install it in Settings → Transcription."))?;
    let whisper_bin = speech.tools.whisper().ok_or_else(|| fail("The speech engine isn't installed yet. Install it in Settings → Transcription."))?;
    let model_id = app.state::<AppState>().with_hub(|h| h.setting("whisper_model"))?.unwrap_or_else(|| super::tools::DEFAULT_MODEL.into());
    let (model, _) = speech.tools.model(&model_id).or_else(|| speech.tools.model(super::tools::DEFAULT_MODEL)).ok_or_else(|| fail("The speech model isn't downloaded yet. Download it in Settings → Transcription."))?;

    let scratch = Scratch::new(&speech.tmp)?; // everything below lives here and is deleted however this ends
    let source = match (&t.url, &t.file) {
        (Some(url), _) => {
            say(app, item, &format!("Downloading the audio of “{}”…", t.title), Some(0));
            let mut cmd = ytdlp(&speech)?;
            cmd.args(["-f", "worstaudio/bestaudio/worst", "--newline", "-o"]).arg(scratch.0.join("audio.%(ext)s")).arg(url);
            proc::run(cmd, cancel, |l| {
                if let Some(p) = l.strip_prefix("[download]").and_then(|r| r.trim().split('%').next()?.trim().parse::<f32>().ok()) {
                    say(app, item, "Downloading the audio…", Some(p as u32));
                }
            })
            .await?;
            std::fs::read_dir(&scratch.0)?.flatten().map(|e| e.path()).find(|p| p.file_stem().is_some_and(|s| s == "audio")).ok_or_else(|| fail("The audio didn't download."))?
        }
        (None, Some(file)) => file.clone(),
        _ => return Err(fail("Nothing to transcribe.")),
    };

    say(app, item, "Preparing the audio…", None);
    let wav = scratch.0.join("sound.wav");
    let mut cmd = Command::new(&ffmpeg);
    cmd.args(["-nostdin", "-loglevel", "error", "-y", "-i"]).arg(&source).args(["-vn", "-ac", "1", "-ar", "16000", "-c:a", "pcm_s16le"]).arg(&wav);
    proc::run(cmd, cancel, |_| {}).await.map_err(|e| fail(format!("Couldn't read the audio: {e}")))?;
    if t.url.is_some() {
        std::fs::remove_file(&source).ok(); // the downloaded audio isn't needed any more
    }

    say(app, item, "Listening… this runs on your computer and can take a while.", Some(0));
    let segments = whisper::listen(&whisper_bin, &model, &wav, &scratch.0, cancel, |p| say(app, item, "Listening… this runs on your computer and can take a while.", Some(p))).await?;
    if segments.is_empty() {
        return Err(fail("No speech was found in the audio."));
    }
    let done = saved(app, item, "speech", &segments)?;
    say(app, item, "Done.", Some(100));
    Ok(done)
}

/// Used by the chat: make sure a video has a transcript, fetching captions if it doesn't.
/// Returns whether one exists afterwards (speech-to-text is never started without being asked).
pub async fn ensure(app: &AppHandle, item: &str) -> bool {
    if app.state::<AppState>().with_hub(|h| h.transcript(item)).ok().flatten().is_some() {
        return true;
    }
    let stop = app.state::<Ai>().flag(&format!("tr:{item}"));
    let found = matches!(captions(app, item, &stop).await, Ok(Some(_)));
    app.state::<Ai>().release(&format!("tr:{item}"));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_captions_named_for_the_video_are_read() {
        let dir = std::env::temp_dir().join(format!("sh-caps-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let json = |t: &str| format!(r#"{{"events":[{{"tStartMs":0,"dDurationMs":1000,"segs":[{{"utf8":"{t}"}}]}}]}}"#);
        std::fs::write(dir.join("OTHER.en.json3"), json("wrong video")).unwrap();
        assert!(read_captions(&dir, Some("MINE")).is_none(), "another video's file is ignored");
        std::fs::write(dir.join("MINE.en.json3"), json("right video")).unwrap();
        let got = read_captions(&dir, Some("MINE")).unwrap();
        assert_eq!(got[0].text, "right video");
        std::fs::remove_dir_all(&dir).ok();
    }
}
