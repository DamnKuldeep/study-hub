//! Answering a question: pick up the conversation, let the research agent gather what is needed, then write the
//! answer as a tutor would, telling the interface what is happening along the way.

use super::agent::{self, Inputs};
use super::client::{self, Message, Options};
use super::json::extract_json;
use super::prep::{self, Files};
use super::prompt::{self, Budget};
use super::provider;
use crate::commands::ai::Ai;
use crate::state::AppState;
use serde::Serialize;
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use studyhub_core::library::chats::ChatMessage;
use studyhub_core::{Error, Result};
use tauri::{AppHandle, Emitter, Manager};

/// Longest answer asked for.
const ANSWER_TOKENS: usize = 5_000;
/// How many times an answer cut off by the length limit is carried on.
const MAX_CONTINUATIONS: usize = 2;

#[derive(Clone, Serialize)]
pub struct Step {
    pub id: String,
    pub label: String,
    /// running | done | failed | skipped
    pub state: &'static str,
    pub detail: Option<String>,
    /// How long the step took, in seconds, once it has ended.
    pub secs: Option<f32>,
    #[serde(skip)]
    pub started: std::time::Instant,
}

/// The steps taken so far, pushed to the interface every time one changes.
pub struct Steps<'a> {
    pub app: &'a AppHandle,
    pub request: &'a str,
    pub list: Vec<Step>,
    /// When the whole answer began.
    pub began: std::time::Instant,
}

impl Steps<'_> {
    fn emit(&self) {
        #[derive(Clone, Serialize)]
        struct Payload<'a> {
            request: &'a str,
            steps: &'a [Step],
        }
        let _ = self.app.emit("ai-steps", Payload { request: self.request, steps: &self.list });
    }
    pub fn begin(&mut self, id: &str, label: &str) {
        self.list.push(Step { id: id.into(), label: label.into(), state: "running", detail: None, secs: None, started: std::time::Instant::now() });
        self.emit();
    }
    pub fn end(&mut self, id: &str, state: &'static str, detail: Option<String>) {
        if let Some(s) = self.list.iter_mut().find(|s| s.id == id) {
            s.state = state;
            s.detail = detail;
            s.secs = Some((s.started.elapsed().as_secs_f32() * 10.0).round() / 10.0);
        }
        self.emit();
    }
}

/// Lets the interface say what is going on while a busy server is waited for.
pub(super) fn wait_notice(app: &AppHandle, request: &str) -> client::Notify {
    #[derive(Clone, Serialize)]
    struct Wait {
        request: String,
        text: String,
    }
    let app = app.clone();
    let request = request.to_string();
    client::Notify(std::sync::Arc::new(move |text| {
        let _ = app.emit("ai-wait", Wait { request: request.clone(), text });
    }))
}

fn fail(msg: impl Into<String>) -> Error {
    Error::Invalid(msg.into())
}

pub(super) async fn quick(app: &AppHandle, ep: &client::Endpoint, messages: Vec<Message>, max_tokens: u32, stop: &AtomicBool) -> Result<String> {
    let ai = app.state::<Ai>();
    let opts = Options { temperature: 0.1, max_tokens, ..Options::default() };
    Ok(client::chat_stream(&ai.http, ep, &messages, opts, stop, |_| {}).await?.trim().to_string())
}

/// Ask for JSON; if the server refuses the JSON mode, ask again plainly. A provider error (bad key, limits) is
/// passed on as it is; only an unreadable reply becomes the generic message.
pub(super) async fn ask_json(app: &AppHandle, ep: &client::Endpoint, system: &str, user: String, max_tokens: u32, stop: &AtomicBool) -> Result<Value> {
    let ai = app.state::<Ai>();
    let messages = vec![Message::new("system", system), Message::new("user", user)];
    let mut last: Option<Error> = None;
    for json_mode in [true, false] {
        let opts = Options { temperature: 0.2, max_tokens, json: json_mode };
        match client::chat_stream(&ai.http, ep, &messages, opts, stop, |_| {}).await {
            Ok(text) => {
                if let Some(v) = extract_json(&text) {
                    return Ok(v);
                }
                last = None;
            }
            Err(e) => last = Some(e),
        }
        if stop.load(Ordering::Relaxed) {
            break;
        }
    }
    Err(last.unwrap_or_else(|| fail("The model didn't give a usable reply. Try again, or choose a larger model in Settings.")))
}

fn clip(s: &str, n: usize) -> String {
    let t: String = s.chars().take(n).collect();
    if s.chars().count() > n { format!("{t}…") } else { t }
}

/// The last few turns in a few lines, for the research agent.
fn recent_lines(earlier: &[(i64, String, String)], summary: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    if !summary.is_empty() {
        lines.push(format!("(earlier) {}", clip(summary, 400)));
    }
    let recent: Vec<_> = earlier.iter().rev().take(4).rev().collect();
    for (i, (_, role, content)) in recent.iter().enumerate() {
        // the latest message is shown at more length: it is what a follow-up most often refers to
        let n = if i + 1 == recent.len() { 900 } else { 260 };
        lines.push(format!("{}: {}", if role == "user" { "Student" } else { "You" }, clip(&content.replace('\n', " "), n)));
    }
    lines.join("\n")
}

/// Do everything for one question and save the answer. Emits steps and text as it goes.
pub async fn run(app: &AppHandle, request: &str, chat_id: &str, question: &str, stop: &AtomicBool) -> Result<ChatMessage> {
    let state = app.state::<AppState>();
    let ai = app.state::<Ai>();
    let mut steps = Steps { app, request, list: Vec::new(), began: std::time::Instant::now() };
    // The agent decides about the web. Only an explicit request in the question itself changes that.
    let web = super::web::mode_for(question);

    let mut endpoint = provider::endpoint(app)?;
    endpoint.notify = Some(wait_notice(app, request));
    let (chat, all) = state.with_hub(|h| Ok((h.chat(chat_id)?, h.chat_messages(chat_id)?)))?;
    // The question just asked is the last message; it isn't history yet. A question left unanswered earlier is dropped from history.
    let mut earlier: Vec<(i64, String, String)> = Vec::new();
    for (i, m) in all.iter().enumerate().take(all.len().saturating_sub(1)) {
        let answered = all.get(i + 1).is_some_and(|n| n.role != m.role) || m.role == "assistant";
        if answered {
            earlier.push((m.ord, m.role.clone(), m.content.clone()));
        }
    }
    // The model's own window (within sensible limits) decides how much history, sources and answer fit.
    let window = ai.window(app).await;
    let budget = Budget::new(window);
    let earlier = prompt::compact_history(earlier);

    // keep the conversation short enough
    let mut summary = chat.summary.clone();
    let mut upto = chat.summary_upto;
    let plan = prompt::plan_history(&earlier, &summary, chat.summary_upto, budget.history);
    if plan.needs_summary {
        steps.begin("condense", "Condensing the earlier conversation");
        // A reasoning model can spend a small allowance on its thinking and return nothing, so the allowance is generous,
        // and if no summary comes back one is made without the model. The history always gets shorter.
        let (text, how) = match quick(app, &endpoint, prompt::summary_request(&summary, &plan.unsummarised), 1_000, stop).await {
            Ok(text) if !text.is_empty() => (text, None),
            _ => (prompt::fallback_summary(&summary, &plan.unsummarised), Some("Shortened the earlier messages without the model.".to_string())),
        };
        state.with_hub(|h| h.set_chat_summary(chat_id, &text, plan.verbatim_from))?;
        summary = text;
        upto = plan.verbatim_from;
        steps.end("condense", "done", how);
    }

    // The AI is for a file or video the student has open, with whatever they added: never the whole library.
    let scope = chat.scope.clone();
    if scope.items.is_empty() && scope.folders.is_empty() && scope.tags.is_empty() {
        return Err(fail("Open a file or video and ask from there."));
    }
    // get ready: captions for chosen videos, and a description of the files
    let missing = prep::captions(app, &mut steps, &scope, stop).await;
    let files = Files::load(app, &scope, &missing);

    // research
    let recent = recent_lines(&earlier, &summary);
    let inputs = Inputs { app, ep: &endpoint, question, recent: &recent, scope: &scope, files: &files, web, budget: budget.passages, stop };
    let found = agent::research(&inputs, &mut steps).await?;
    if stop.load(Ordering::Relaxed) {
        return finish(app, request, chat_id, "Stopped.", &steps, "stopped", None);
    }

    // The open file is the first item. If it is a video with no transcript and nothing was found, offer to transcribe it.
    let single = scope.items.first().map(String::as_str);
    if found.passages.is_empty() && !found.used_web && !found.skipped {
        // a single video with nothing to read: the audio can be transcribed if the person agrees
        if let Some(m) = single.and_then(|id| missing.iter().find(|m| m.item_id == id)) {
            let text = format!("“{}” has no transcript yet, so there is nothing to read in it. I can listen to the audio and write one. It takes a few minutes and stays saved.", m.title);
            return finish(app, request, chat_id, &text, &steps, "needs_transcript", Some(&m.item_id));
        }
    }

    // write the answer
    let about = files.about();
    // The web was wanted but could not be reached: say so, and answer from what there is.
    let web_note = found.web_down.as_deref().filter(|_| web != "off").map(|why| format!("\nWeb search was wanted but could not be used ({why}) Say so in one short line, then answer from the sources and your own knowledge, and label what is from your own knowledge. Do not claim to have checked the web.")).unwrap_or_default();
    let skipped = found.skipped;
    let found_passages = prompt::merge_adjacent(found.passages);
    let compose = |passage_budget: usize| -> (Vec<Message>, bool) {
        let packed = prompt::pack_from(&found_passages, passage_budget, 1);
        let sources_text = prompt::sources_block(&packed);
        let mut system = format!("{}\n\nToday is {}.", prompt::TUTOR, agent::today());
        if !summary.is_empty() {
            system.push_str(&format!("\n\nEarlier in this conversation: {summary}"));
        }
        let mut messages = vec![Message::new("system", system)];
        for (ord, role, content) in &earlier {
            if *ord >= upto {
                messages.push(Message::new(role, content));
            }
        }
        let computed = if found.computed.is_empty() { String::new() } else { format!("\nComputed by running code (exact: use these numbers, do not recompute them):\n{}\n", found.computed.iter().map(|(what, out)| format!("- {what}:\n{out}")).collect::<Vec<_>>().join("\n")) };
        let user = if packed.is_empty() && found.skipped {
            format!("No new lookup was made: this builds on the conversation so far.{about}{computed}\nAnswer from the conversation and your own knowledge. Do not add any note about sources or about files not matching: nothing was searched, because none was needed.\n\nQuestion: {question}")
        } else if packed.is_empty() {
            let why = if web == "off" { "The student turned web search off." } else if found.used_web { "The web search found nothing usable." } else { "Nothing in the student's files was looked up or matched." };
            format!("No sources were found. {why}{about}{computed}\nAnswer from your own knowledge and the conversation so far. If the conversation above already answered from their files, build on that and do not say that nothing matched. Otherwise, only when the question is about their material, say in one short line that the files had nothing on it. If the question is about what a specific file says, do not guess; say you could not find it and suggest how to ask.{web_note}\n\nQuestion: {question}")
        } else {
            let spread = if prompt::is_overview(question) { "\n(These are excerpts taken through the sources, not all of them. Say that the answer is based on them.)" } else { "" };
            format!("Sources:\n\n{sources_text}{spread}{about}{web_note}{computed}\n\nQuestion: {question}")
        };
        messages.push(Message::new("user", user));
        (messages, packed.is_empty())
    };

    steps.begin("answer", "Writing the answer");
    let opts = Options { temperature: 0.3, max_tokens: budget.answer.min(ANSWER_TOKENS) as u32, ..Options::default() };
    let id = request.to_string();
    let send = |messages: Vec<Message>| {
        let (id, ai_http) = (id.clone(), ai.http.clone());
        let (opts, endpoint) = (opts.clone(), endpoint.clone());
        async move {
            client::chat_stream_ex(&ai_http, &endpoint, &messages, opts, stop, |t| {
                #[derive(Clone, Serialize)]
                struct Token {
                    request: String,
                    text: String,
                }
                let _ = app.emit("ai-token", Token { request: id.clone(), text: t.to_string() });
            })
            .await
        }
    };
    let (messages, mut no_sources) = compose(budget.passages);
    let mut sent = messages.clone();
    let mut result = send(messages).await;
    // The model's real window was smaller than assumed: say less from the sources and ask once more.
    if let Err(e) = &result {
        if prompt::is_too_long(&e.to_string()) && !stop.load(Ordering::Relaxed) {
            steps.end("answer", "skipped", Some("The model's window was smaller than expected. Using fewer sources.".into()));
            steps.begin("answer2", "Writing the answer");
            let (messages, none) = compose(budget.passages / 2);
            no_sources = none;
            sent = messages.clone();
            result = send(messages).await;
            if let Err(e) = &result {
                steps.end("answer2", "failed", Some(e.to_string()));
            }
        }
    }
    let first = match result {
        Ok(t) => t,
        Err(e) => {
            steps.end("answer", "failed", Some(e.to_string()));
            return Err(e);
        }
    };
    let (mut raw, mut cut_off) = (first.text, first.cut_off);
    if raw.trim().is_empty() && !stop.load(Ordering::Relaxed) {
        steps.end("answer", "failed", Some("The model returned nothing.".into()));
        return Err(fail("The model returned an empty answer. Try again, or choose another model in Settings."));
    }
    steps.end("answer", "done", None);
    steps.end("answer2", "done", None);
    // The model stopped because it ran out of room, not because it was finished: let it carry on from where it stopped.
    let mut rounds = 0;
    while cut_off && rounds < MAX_CONTINUATIONS && !stop.load(Ordering::Relaxed) {
        rounds += 1;
        steps.begin("continue", "Continuing the answer");
        let mut more = sent.clone();
        more.push(Message::new("assistant", raw.clone()));
        more.push(Message::new("user", prompt::CONTINUE));
        match send(more).await {
            Ok(next) => {
                raw.push_str(&next.text);
                cut_off = next.cut_off;
                steps.end("continue", "done", None);
            }
            Err(e) => {
                steps.end("continue", "failed", Some(e.to_string()));
                break;
            }
        }
    }
    // Half of a picture cannot be drawn: an answer that still ends inside a block loses that block.
    raw = prompt::drop_open_fence(&raw);

    let mut text = super::visuals::normalize(&prompt::strip_citations(&raw));
    // Every picture is checked in the window first; one that would fail is repaired before the student sees it.
    if !stop.load(Ordering::Relaxed) && !super::visuals::find_blocks(&text).is_empty() {
        steps.begin("check", "Checking the pictures");
        let (checked, repaired, broken) = super::visuals::check_and_repair(app, &endpoint, &text, stop).await;
        text = checked;
        let detail = match (repaired, broken) {
            (0, 0) => None,
            (r, 0) => Some(format!("Repaired {r} before showing {}.", if r == 1 { "it" } else { "them" })),
            (_, b) => Some(format!("{b} could not be repaired.")),
        };
        steps.end("check", if broken > 0 { "failed" } else { "done" }, detail);
    }
    let mode = if skipped { "chat" } else if no_sources { "general" } else { "sources" };
    finish(app, request, chat_id, &text, &steps, mode, None)
}

fn finish(app: &AppHandle, request: &str, chat_id: &str, text: &str, steps: &Steps, mode: &str, item: Option<&str>) -> Result<ChatMessage> {
    let extra = serde_json::json!({ "steps": steps.list, "mode": mode, "request": request, "item": item, "secs": steps.began.elapsed().as_secs() }).to_string();
    app.state::<AppState>().with_hub(|h| h.add_chat_message(chat_id, "assistant", text, &extra))
}

/// Used by the command: run, then tell the interface how it ended.
pub async fn run_and_report(app: AppHandle, request: String, chat_id: String, question: String) {
    let ai = app.state::<Ai>();
    let stop = ai.flag(&request);
    let outcome = run(&app, &request, &chat_id, &question, &stop).await;
    ai.release(&request);
    #[derive(Clone, Serialize)]
    struct Done {
        request: String,
        message: Option<ChatMessage>,
        error: Option<String>,
    }
    let done = match outcome {
        Ok(m) => Done { request, message: Some(m), error: None },
        Err(e) => Done { request, message: None, error: Some(e.to_string()) },
    };
    let _ = app.emit("ask-done", done);
}
