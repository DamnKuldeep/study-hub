//! Getting ready to answer: captions for chosen videos that have no transcript, and a short description of the chosen files.

use super::ask::Steps;
use futures_util::StreamExt;
use crate::speech::{job, Speech};
use crate::state::AppState;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use studyhub_core::knowledge::retrieve::ScopeItem;
use studyhub_core::knowledge::Scope;
use studyhub_core::library::transcripts::MediaStatus;
use tauri::{AppHandle, Manager};

/// Videos whose captions are fetched for one question.
const MAX_FETCH: usize = 4;
/// Files listed to the agent by name.
pub const LISTED: usize = 24;

fn title(t: &str) -> String {
    t.chars().take(48).collect()
}

/// Fetch captions for the chosen videos that have no transcript. Returns the videos that still have none.
/// Only for a chosen file, folder or tag: searching the whole library never starts downloads.
pub async fn captions(app: &AppHandle, steps: &mut Steps<'_>, scope: &Scope, stop: &AtomicBool) -> Vec<MediaStatus> {
    if scope.items.is_empty() && scope.folders.is_empty() && scope.tags.is_empty() {
        return Vec::new();
    }
    let Ok(media) = app.state::<AppState>().with_hub(|h| h.media_in(scope)) else { return Vec::new() };
    let mut missing: Vec<MediaStatus> = media.into_iter().filter(|m| m.source.is_none()).collect();
    if missing.is_empty() || app.state::<Speech>().tools.ytdlp().is_none() {
        return missing;
    }
    let todo: Vec<MediaStatus> = missing.iter().filter(|m| m.kind == "video").take(MAX_FETCH).cloned().collect();
    let mut got: HashSet<String> = HashSet::new();
    for (i, m) in todo.iter().enumerate() {
        steps.begin(&format!("captions{i}"), &format!("Getting captions for “{}”", title(&m.title)));
    }
    // The videos are fetched side by side, two at a time.
    let work: Vec<_> = todo.iter().map(|m| async move { !stop.load(Ordering::Relaxed) && job::ensure(app, &m.item_id).await }).collect();
    let results: Vec<bool> = futures_util::stream::iter(work).buffered(2).collect().await;
    for (i, (m, ok)) in todo.iter().zip(results).enumerate() {
        if ok {
            steps.end(&format!("captions{i}"), "done", None);
            got.insert(m.item_id.clone());
        } else {
            steps.end(&format!("captions{i}"), "skipped", Some("No captions available".into()));
        }
    }
    missing.retain(|m| !got.contains(&m.item_id));
    missing
}

/// The files in scope as the agent sees them: a tag (F1, F2…) for each, what it is, and whether it can be read.
pub struct Files {
    pub list: Vec<(String, ScopeItem, Option<String>)>,
    pub total: i64,
    /// The file or video the student has open, which the question is about unless it says otherwise: (id, title).
    pub focus: Option<(String, String)>,
}

impl Files {
    pub fn load(app: &AppHandle, scope: &Scope, no_transcript: &[MediaStatus]) -> Self {
        let state = app.state::<AppState>();
        let (mut items, total) = state.with_hub(|h| h.scope_items(scope, LISTED as usize)).unwrap_or_default();
        // The open file comes first, whatever the order of the rest.
        let focus_id = scope.items.first().cloned();
        if let Some(pos) = focus_id.as_ref().and_then(|id| items.iter().position(|it| &it.id == id)) {
            let open = items.remove(pos);
            items.insert(0, open);
        }
        let focus = focus_id.and_then(|id| state.with_hub(|h| h.item(&id)).ok().map(|it| (id, it.title)));
        let list = items
            .into_iter()
            .enumerate()
            .map(|(i, it)| {
                let note = if no_transcript.iter().any(|m| m.item_id == it.id) {
                    Some("no transcript yet".to_string())
                } else if it.kind == "pdf" {
                    state.with_hub(|h| h.scan_info(&it.id)).ok().filter(|s| !s.blank.is_empty()).map(|s| format!("{} pages, {} of them have no text (scanned): pages {}", s.total, s.blank.len(), ranges(&s.blank)))
                } else {
                    None
                };
                (format!("F{}", i + 1), it, note)
            })
            .collect();
        Self { list, total, focus }
    }

    pub fn id_of(&self, tag: &str) -> Option<&ScopeItem> {
        let tag = tag.trim().to_uppercase();
        self.list.iter().find(|(t, _, _)| *t == tag).map(|(_, it, _)| it)
    }

    pub fn describe(&self) -> String {
        if self.list.is_empty() {
            return "The open file has no readable text yet, and nothing else was added.".into();
        }
        let open = self.focus.as_ref().map(|(id, _)| id.as_str());
        let mut lines: Vec<String> = self.list.iter().map(|(tag, it, note)| format!("{tag}: \"{}\" ({}, {} passages{}){}", it.title, it.kind, it.passages, note.as_ref().map(|n| format!("; {n}")).unwrap_or_default(), if Some(it.id.as_str()) == open { "  <- open now" } else { "" })).collect();
        if self.total as usize > self.list.len() {
            lines.push(format!("…and {} more files (search finds them).", self.total as usize - self.list.len()));
        }
        if let Some((_, title)) = &self.focus {
            lines.insert(0, format!("The student has \"{title}\" open. The question is about it unless the question names something else. Files after it were added by the student for extra context."));
        }
        lines.join("\n")
    }

    /// One line for the writer: what is open, and what else was added.
    pub fn about(&self) -> String {
        let others: Vec<String> = self.list.iter().filter(|(_, it, _)| Some(it.id.as_str()) != self.focus.as_ref().map(|(id, _)| id.as_str())).take(7).map(|(_, it, _)| format!("“{}”", it.title)).collect();
        match (&self.focus, others.is_empty()) {
            (Some((_, t)), true) => format!("\nThe student has “{t}” open and is asking about it."),
            (Some((_, t)), false) => format!("\nThe student has “{t}” open and is asking about it; they also added: {}.", others.join(", ")),
            (None, false) => format!("\nThe student has chosen: {}.", others.join(", ")),
            (None, true) => String::new(),
        }
    }
}

/// "3-5, 9, 12-14" from page numbers.
pub fn ranges(pages: &[i64]) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < pages.len() {
        let mut j = i;
        while j + 1 < pages.len() && pages[j + 1] == pages[j] + 1 {
            j += 1;
        }
        out.push(if j > i { format!("{}-{}", pages[i], pages[j]) } else { pages[i].to_string() });
        i = j + 1;
        if out.len() >= 8 {
            out.push("…".into());
            break;
        }
    }
    out.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_numbers_are_written_as_ranges() {
        assert_eq!(ranges(&[3, 4, 5, 9, 12, 13]), "3-5, 9, 12-13");
        assert_eq!(ranges(&[]), "");
        assert_eq!(ranges(&[1, 3, 5, 7, 9, 11, 13, 15, 17, 19]), "1, 3, 5, 7, 9, 11, 13, 15, …");
    }
}
