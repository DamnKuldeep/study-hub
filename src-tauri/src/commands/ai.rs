//! The AI settings and the chat connection: which provider and model, the list of models, chats, and the few
//! things the window does for the agent (drawing PDF pages).

use crate::commands::settings::secret;
use crate::llm::client::{self, Message, Options};
use crate::llm::provider::{self, ModelEntry, Provider};
use crate::llm::vision;
use crate::state::AppState;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use studyhub_core::knowledge::store::Stats;
use studyhub_core::knowledge::{Passage, Scope};
use studyhub_core::library::chats::{Chat, ChatMessage};
use studyhub_core::library::scans::ScanInfo;
use studyhub_core::{Error, Result};
use tauri::{AppHandle, Emitter, Manager, State};

/// How long a downloaded model list is reused.
const MODELS_FRESH: Duration = Duration::from_secs(600);

/// Shared by every AI feature: one HTTP client, the requests that can be stopped, the pages waiting to be drawn,
/// and the last model lists.
pub struct Ai {
    pub http: reqwest::Client,
    stops: Mutex<HashMap<String, Arc<AtomicBool>>>,
    pub renders: Mutex<HashMap<String, tokio::sync::oneshot::Sender<String>>>,
    models: Mutex<HashMap<&'static str, (Instant, Vec<ModelEntry>)>>,
}

impl Ai {
    pub fn new(_root: std::path::PathBuf) -> Self {
        let http = reqwest::Client::builder().connect_timeout(Duration::from_secs(15)).read_timeout(Duration::from_secs(180)).build().expect("http client");
        Self { http, stops: Mutex::new(HashMap::new()), renders: Mutex::new(HashMap::new()), models: Mutex::new(HashMap::new()) }
    }

    /// How much the chosen model can read at once, in tokens: what the provider lists for it, kept within sensible
    /// limits, or 32,000 when that isn't known. Looks the list up once if it hasn't been fetched yet.
    pub async fn window(&self, app: &AppHandle) -> usize {
        const DEFAULT: usize = 32_000;
        let state = app.state::<AppState>();
        let Some(p) = provider::active(&state) else { return DEFAULT };
        let Ok(Some(model)) = setting(&state, p.model_setting()) else { return DEFAULT };
        let find = |list: &[ModelEntry]| list.iter().find(|m| m.id == model).and_then(|m| m.context);
        let cached = self.models.lock().unwrap().get(p.label()).map(|(_, l)| l.clone());
        let ctx = match cached {
            Some(l) => find(&l),
            None => match provider::list_models(&self.http, p).await {
                Ok(l) => {
                    let c = find(&l);
                    self.models.lock().unwrap().insert(p.label(), (Instant::now(), l));
                    c
                }
                Err(_) => None,
            },
        };
        ctx.map(|c| (c as usize).clamp(8_192, 64_000)).unwrap_or(DEFAULT)
    }

    pub fn flag(&self, key: &str) -> Arc<AtomicBool> {
        let flag = Arc::new(AtomicBool::new(false));
        self.stops.lock().unwrap().insert(key.to_string(), flag.clone());
        flag
    }

    pub fn release(&self, key: &str) {
        self.stops.lock().unwrap().remove(key);
    }

    pub fn stop(&self, key: &str) {
        if let Some(f) = self.stops.lock().unwrap().get(key) {
            f.store(true, Ordering::Relaxed);
        }
    }
}

fn fail(msg: impl Into<String>) -> Error {
    Error::Invalid(msg.into())
}

fn setting(state: &AppState, key: &str) -> Result<Option<String>> {
    state.with_hub(|h| h.setting(key))
}

// ---- status and models ----

#[derive(Serialize)]
pub struct AiStatus {
    /// "openrouter", "nim" or "off".
    mode: String,
    openrouter_model: String,
    nim_model: String,
    vision_model: String,
    openrouter_key_saved: bool,
    nim_key_saved: bool,
}

#[tauri::command]
pub fn ai_status(s: State<'_, AppState>) -> Result<AiStatus> {
    let mode = provider::active(&s).map(|p| match p {
        Provider::OpenRouter => "openrouter",
        Provider::Nim => "nim",
    });
    Ok(AiStatus {
        mode: mode.unwrap_or("off").into(),
        openrouter_model: setting(&s, "openrouter_model")?.unwrap_or_default(),
        nim_model: setting(&s, "nim_model")?.unwrap_or_default(),
        vision_model: setting(&s, "vision_model")?.unwrap_or_default(),
        openrouter_key_saved: secret("openrouter_api_key")?.is_some(),
        nim_key_saved: secret("nvidia_api_key")?.is_some(),
    })
}

/// Every web search service with what the app has used of it and whether it can be used right now.
#[tauri::command]
pub fn web_status(app: tauri::AppHandle) -> Vec<crate::llm::quota::Status> {
    crate::llm::web::status(&app)
}

#[derive(Serialize)]
pub struct Models {
    /// What the provider offers, best known first is up to the window.
    list: Vec<ModelEntry>,
    /// Good starting choices that are in the list (or that the list can't confirm).
    suggested: Vec<ModelEntry>,
}

/// The models a provider offers, kept for ten minutes unless `refresh` is set.
#[tauri::command]
pub async fn ai_models(ai: State<'_, Ai>, provider: String, refresh: Option<bool>) -> Result<Models> {
    let p = Provider::parse(&provider).ok_or_else(|| fail("Unknown provider."))?;
    let cached = ai.models.lock().unwrap().get(p.label()).filter(|(at, _)| at.elapsed() < MODELS_FRESH && !refresh.unwrap_or(false)).map(|(_, l)| l.clone());
    let list = match cached {
        Some(l) => l,
        None => {
            let l = provider::list_models(&ai.http, p).await?;
            ai.models.lock().unwrap().insert(p.label(), (Instant::now(), l.clone()));
            l
        }
    };
    let suggested = provider::suggested(p, &list);
    Ok(Models { list, suggested })
}

// ---- talking to a model ----

#[derive(Clone, Serialize)]
struct Token {
    request: String,
    text: String,
}

#[derive(Clone, Serialize)]
struct Done {
    request: String,
    text: String,
    error: Option<String>,
}

/// Send a conversation to the model. The answer arrives as `ai-token` events and ends with `ai-done`.
#[tauri::command]
pub fn ai_chat(app: AppHandle, request: String, messages: Vec<Message>, max_tokens: Option<u32>) -> Result<()> {
    let stop = app.state::<Ai>().flag(&request);
    tauri::async_runtime::spawn(async move {
        let ai = app.state::<Ai>();
        let outcome = async {
            let endpoint = provider::endpoint(&app)?;
            let opts = Options { max_tokens: max_tokens.unwrap_or(1024).min(4096), ..Options::default() };
            let id = request.clone();
            client::chat_stream(&ai.http, &endpoint, &messages, opts, &stop, |t| {
                let _ = app.emit("ai-token", Token { request: id.clone(), text: t.to_string() });
            })
            .await
        }
        .await;
        ai.release(&request);
        let (text, error) = match outcome {
            Ok(t) => (t, None),
            Err(e) => (String::new(), Some(e.to_string())),
        };
        let _ = app.emit("ai-done", Done { request, text, error });
    });
    Ok(())
}

#[tauri::command]
pub fn ai_stop(ai: State<'_, Ai>, request: String) {
    ai.stop(&request);
}

// ---- the knowledge base ----

#[derive(Serialize)]
pub struct KnowledgeStatus {
    #[serde(flatten)]
    stats: Stats,
}

#[tauri::command]
pub fn ai_knowledge(s: State<'_, AppState>) -> Result<KnowledgeStatus> {
    Ok(KnowledgeStatus { stats: s.with_hub(|h| h.knowledge_stats(""))? })
}

/// The passages that best match some words. Used by Ask's source preview and the test box in Settings.
#[tauri::command]
pub fn ai_retrieve(s: State<'_, AppState>, question: String, scope: Option<Scope>, limit: Option<usize>) -> Result<Vec<Passage>> {
    s.with_hub(|h| h.retrieve(&question, None, &scope.unwrap_or_default(), limit.unwrap_or(8).min(30)))
}

// ---- chats ----

#[derive(Serialize)]
pub struct ChatWithMessages {
    chat: Chat,
    messages: Vec<ChatMessage>,
}

fn with_messages(h: &studyhub_core::Hub, chat: Chat) -> Result<ChatWithMessages> {
    let messages = h.chat_messages(&chat.id)?;
    Ok(ChatWithMessages { chat, messages })
}

/// The chat to show when the panel opens on this scope: the latest one about it, if any.
#[tauri::command]
pub fn ai_chat_for_scope(s: State<'_, AppState>, scope: Scope) -> Result<Option<ChatWithMessages>> {
    s.with_hub(|h| h.latest_chat_for(&scope)?.map(|c| with_messages(h, c)).transpose())
}

#[tauri::command]
pub fn ai_chat_open(s: State<'_, AppState>, id: String) -> Result<ChatWithMessages> {
    s.with_hub(|h| with_messages(h, h.chat(&id)?))
}

#[tauri::command]
pub fn ai_chat_list(s: State<'_, AppState>) -> Result<Vec<Chat>> {
    s.with_hub(|h| h.chats())
}

#[tauri::command]
pub fn ai_chat_rename(s: State<'_, AppState>, id: String, title: String) -> Result<()> {
    s.with_hub(|h| h.rename_chat(&id, &title))
}

#[tauri::command]
pub fn ai_chat_delete(s: State<'_, AppState>, id: String) -> Result<()> {
    s.with_hub(|h| h.delete_chat(&id))
}

#[tauri::command]
pub fn ai_chat_set_scope(s: State<'_, AppState>, id: String, scope: Scope) -> Result<()> {
    s.with_hub(|h| h.set_chat_scope(&id, &scope))
}

#[tauri::command]
pub fn ai_message_delete(s: State<'_, AppState>, id: String) -> Result<()> {
    s.with_hub(|h| h.delete_chat_message(&id))
}

#[derive(Serialize)]
pub struct Asked {
    chat: Chat,
    message: ChatMessage,
}

/// Ask a question in a chat (made on the spot if `chat_id` is empty). Returns at once with the saved
/// question; progress arrives as `ai-steps` and `ai-token` events and the end as `ask-done`.
#[tauri::command]
pub fn ai_ask(app: AppHandle, request: String, chat_id: Option<String>, scope: Scope, question: String) -> Result<Asked> {
    let question = question.trim().to_string();
    if question.is_empty() {
        return Err(fail("Type a question first."));
    }
    provider::endpoint(&app)?; // say what is missing before anything is saved
    let state = app.state::<AppState>();
    let (chat, message) = state.with_hub(|h| {
        let chat = match &chat_id {
            Some(id) => h.chat(id)?,
            None => h.create_chat(&scope)?,
        };
        let message = h.add_chat_message(&chat.id, "user", &question, "{}")?;
        Ok((chat, message))
    })?;
    let id = chat.id.clone();
    tauri::async_runtime::spawn(crate::llm::ask::run_and_report(app, request, id, question));
    Ok(Asked { chat, message })
}

#[tauri::command]
pub fn ai_scope_info(s: State<'_, AppState>, scope: Scope) -> Result<studyhub_core::knowledge::ScopeInfo> {
    s.with_hub(|h| h.scope_info(&scope))
}

// ---- pages as pictures ----

/// The window answers a `render-page` request with the drawn page (a `data:` picture) or a message saying why not.
#[tauri::command]
pub fn ai_deliver_page(app: AppHandle, id: String, data: String) {
    vision::deliver(&app, &id, data);
}

/// How many pages of a document have no text of their own.
#[tauri::command]
pub fn ai_scan_info(s: State<'_, AppState>, item: String) -> Result<ScanInfo> {
    s.with_hub(|h| h.scan_info(&item))
}

/// Read every page without text (up to a limit) with the vision model, so they become searchable.
/// Progress arrives as `scan-progress`; the end as `scan-done`.
#[tauri::command]
pub fn ai_read_scans(app: AppHandle, request: String, item: String) -> Result<()> {
    provider::vision_endpoint(&app).ok_or_else(|| fail("Choose a model that can look at images in Settings first."))?;
    tauri::async_runtime::spawn(vision::read_all_and_report(app, request, item));
    Ok(())
}
