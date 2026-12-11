//! Seeing pages: a PDF page is drawn by the window (it already has a PDF reader), sent to a model that can look at
//! pictures, and what it read is brought back as text. Scanned pages become searchable this way.

use futures_util::StreamExt;
use super::ask::Steps;
use super::client::{self, Endpoint, Message, Options};
use super::provider;
use crate::commands::ai::Ai;
use crate::state::AppState;
use base64::Engine as _;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use studyhub_core::{Error, Result};
use tauri::{AppHandle, Emitter, Manager};

const DRAW_TIMEOUT: Duration = Duration::from_secs(40);
const MAX_IMAGE_FILE: u64 = 8 * 1024 * 1024;
/// Pages read in one go, so a long scan can't run up a large bill unnoticed.
pub const MAX_PAGES: usize = 4;

fn fail(msg: impl Into<String>) -> Error {
    Error::Invalid(msg.into())
}

const READ_PROMPT: &str = "You read one page of a student's document from its picture. Transcribe all the text faithfully, in reading order, \
without correcting or commenting. Write mathematics in LaTeX ($...$ inline, $$...$$ for display). Write tables as Markdown tables. \
Describe each figure, diagram, chart or drawing in square brackets: what it shows, its labels, axes, and key values. \
Handwriting counts as text. If the page has nothing on it, output exactly: [blank page]";

#[derive(Clone, Serialize)]
struct Draw {
    id: String,
    item: String,
    page: i64,
}

/// The window answers a `render-page` event by calling this with the picture (or a message about why not).
pub fn deliver(app: &AppHandle, id: &str, data: String) {
    if let Some(tx) = app.state::<Ai>().renders.lock().unwrap().remove(id) {
        let _ = tx.send(data);
    }
}

/// A picture of a page of a PDF, as a `data:` address. Photos and scans stored as images are read from disk.
pub async fn page_image(app: &AppHandle, item: &str, page: i64) -> Result<String> {
    let image_file = app.state::<AppState>().with_hub(|h| {
        let it = h.item(item)?;
        Ok((it.kind == "image").then(|| h.file_path(&it)).flatten().map(|p| (p, it.ext)))
    })?;
    if let Some((path, ext)) = image_file {
        if std::fs::metadata(&path)?.len() > MAX_IMAGE_FILE {
            return Err(fail("That image is too large to send (over 8 MB)."));
        }
        let mime = match ext.as_deref().unwrap_or("png") {
            "jpg" | "jpeg" => "image/jpeg",
            "webp" => "image/webp",
            "gif" => "image/gif",
            _ => "image/png",
        };
        return Ok(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(std::fs::read(path)?)));
    }
    let id = format!("draw-{}", studyhub_core::util::new_id());
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.state::<Ai>().renders.lock().unwrap().insert(id.clone(), tx);
    let _ = app.emit("render-page", Draw { id: id.clone(), item: item.into(), page });
    match tokio::time::timeout(DRAW_TIMEOUT, rx).await {
        Ok(Ok(data)) if data.starts_with("data:image") => Ok(data),
        Ok(Ok(msg)) => Err(fail(msg)),
        _ => {
            app.state::<Ai>().renders.lock().unwrap().remove(&id);
            Err(fail("The page could not be drawn. Keep the app window open and try again."))
        }
    }
}

/// What a model that can see reads from one page picture. `focus` is the student's question, if the page is
/// being read for it, which adds a short note on what on the page matters.
pub async fn read_image(app: &AppHandle, ep: &Endpoint, image: String, focus: Option<&str>, stop: &AtomicBool) -> Result<String> {
    let ai = app.state::<Ai>();
    let ask = match focus {
        Some(q) => format!("Transcribe this page. Then add a final line starting with \"Relevant:\" saying in one to three sentences what on this page matters for this question: {q}"),
        None => "Transcribe this page.".to_string(),
    };
    let messages = vec![Message::new("system", READ_PROMPT), Message::new("user", ask).with_images(vec![image])];
    let opts = Options { temperature: 0.0, max_tokens: 2200, ..Options::default() };
    let text = client::chat_stream(&ai.http, ep, &messages, opts, stop, |_| {}).await?;
    Ok(text.trim().to_string())
}

/// Read pages of a document with the vision model. Pages that had no text of their own are kept, so they become
/// searchable. Returns (page, text) for each page that could be read.
pub async fn read_pages(app: &AppHandle, steps: &mut Steps<'_>, item: &str, pages: &[i64], focus: Option<&str>, stop: &AtomicBool) -> Result<Vec<(i64, String)>> {
    let mut ep = provider::vision_endpoint(app).ok_or_else(|| fail("No model that can look at images is chosen. Pick a vision model in Settings."))?;
    ep.notify = Some(super::ask::wait_notice(app, steps.request));
    let blank = app.state::<AppState>().with_hub(|h| h.scan_info(item))?.blank;
    let chosen: Vec<i64> = pages.iter().copied().take(MAX_PAGES).collect();
    let ids: Vec<String> = chosen.iter().enumerate().map(|(i, p)| format!("look{p}-{i}")).collect();
    for (id, page) in ids.iter().zip(&chosen) {
        steps.begin(id, &format!("Looking at page {page}"));
    }
    // The pages are drawn and read side by side.
    let ep = &ep;
    let work: Vec<_> = chosen
        .iter()
        .map(|page| async move {
            if stop.load(Ordering::Relaxed) {
                return Err(fail("Stopped."));
            }
            let image = page_image(app, item, *page).await?;
            read_image(app, ep, image, focus, stop).await
        })
        .collect();
    let results: Vec<Result<String>> = futures_util::stream::iter(work).buffered(PARALLEL).collect().await;
    let mut out = Vec::new();
    for ((id, page), result) in ids.iter().zip(&chosen).zip(results) {
        match result {
            Ok(text) if !text.is_empty() && text != "[blank page]" => {
                if blank.contains(page) {
                    let body = text.split("\nRelevant:").next().unwrap_or(&text).to_string();
                    let _ = app.state::<AppState>().with_hub(|h| h.save_ocr(item, *page, &body));
                }
                steps.end(id, "done", None);
                out.push((*page, text));
            }
            Ok(_) => steps.end(id, "skipped", Some("Nothing on the page".into())),
            Err(e) => steps.end(id, "failed", Some(e.to_string())),
        }
    }
    Ok(out)
}

/// Pages read in one bulk run.
const BULK_LIMIT: usize = 60;
/// Pages read at the same time. Kept small so a free model's rate limit is not tripped.
const PARALLEL: usize = 3;

#[derive(Clone, Serialize)]
struct ScanProgress {
    request: String,
    item: String,
    done: usize,
    total: usize,
    error: Option<String>,
}

#[derive(Clone, Serialize)]
struct ScanDone {
    request: String,
    item: String,
    read: usize,
    left: usize,
    error: Option<String>,
}

/// Read the pages of a document that have no text, a few at a time, saving what is read. Stops on the first
/// provider error (a bad key or a limit would fail every page).
pub async fn read_all_and_report(app: AppHandle, request: String, item: String) {
    let stop = app.state::<Ai>().flag(&request);
    let (mut read, mut error) = (0usize, None::<String>);
    let blank = app.state::<AppState>().with_hub(|h| h.scan_info(&item)).map(|s| s.blank).unwrap_or_default();
    let todo: Vec<i64> = blank.iter().copied().take(BULK_LIMIT).collect();
    if let Some(ep) = provider::vision_endpoint(&app) {
        'batches: for (b, batch) in todo.chunks(PARALLEL).enumerate() {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            let _ = app.emit("scan-progress", ScanProgress { request: request.clone(), item: item.clone(), done: b * PARALLEL, total: todo.len(), error: None });
            let (app_r, item_r, ep_r, stop_r) = (&app, &item, &ep, &stop);
            // a few pages at a time, side by side
            let results = futures_util::future::join_all(batch.iter().map(|page| async move {
                let image = page_image(app_r, item_r, *page).await?;
                read_image(app_r, ep_r, image, None, stop_r).await
            }))
            .await;
            for (page, result) in batch.iter().zip(results) {
                match result {
                    Ok(text) => {
                        let body = if text == "[blank page]" { String::new() } else { text };
                        if !body.is_empty() {
                            let _ = app.state::<AppState>().with_hub(|h| h.save_ocr(&item, *page, &body));
                        }
                        read += 1;
                    }
                    Err(e) => {
                        // a bad key or a limit would fail every page: keep what was read and stop
                        error = Some(e.to_string());
                        break 'batches;
                    }
                }
            }
        }
    } else {
        error = Some("Choose a model that can look at images in Settings first.".into());
    }
    app.state::<Ai>().release(&request);
    let left = app.state::<AppState>().with_hub(|h| h.scan_info(&item)).map(|s| s.blank.len()).unwrap_or(0);
    let _ = app.emit("scan-done", ScanDone { request, item, read, left, error });
}
