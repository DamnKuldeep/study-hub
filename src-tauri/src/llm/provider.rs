//! The two places the AI can run: OpenRouter and NVIDIA NIM. Both speak the same API, so the rest of the app
//! only needs an address, a key and a model name.

use super::client::Endpoint;
use crate::commands::settings::secret;
use crate::state::AppState;
use serde::Serialize;
use serde_json::Value;
use studyhub_core::{Error, Result};
use tauri::{AppHandle, Manager};

const OPENROUTER_BASE: &str = "https://openrouter.ai/api/v1";
const NIM_BASE: &str = "https://integrate.api.nvidia.com/v1";

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Provider {
    OpenRouter,
    Nim,
}

fn fail(msg: impl Into<String>) -> Error {
    Error::Invalid(msg.into())
}

impl Provider {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "openrouter" => Some(Self::OpenRouter),
            "nim" => Some(Self::Nim),
            _ => None,
        }
    }
    pub fn base(self) -> &'static str {
        match self {
            Self::OpenRouter => OPENROUTER_BASE,
            Self::Nim => NIM_BASE,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::OpenRouter => "OpenRouter",
            Self::Nim => "NVIDIA NIM",
        }
    }
    pub fn key_name(self) -> &'static str {
        match self {
            Self::OpenRouter => "openrouter_api_key",
            Self::Nim => "nvidia_api_key",
        }
    }
    pub fn model_setting(self) -> &'static str {
        match self {
            Self::OpenRouter => "openrouter_model",
            Self::Nim => "nim_model",
        }
    }
}

fn setting(state: &AppState, key: &str) -> Option<String> {
    state.with_hub(|h| h.setting(key)).ok().flatten().filter(|v| !v.trim().is_empty())
}

/// The provider chosen in Settings, if any. (An old "local" choice counts as none: the local engine is gone.)
/// With nothing chosen yet, NVIDIA NIM is the default; OpenRouter is used instead only if it alone has a key.
pub fn active(state: &AppState) -> Option<Provider> {
    match setting(state, "ai_mode") {
        Some(m) => Provider::parse(&m),
        None => {
            let has = |p: Provider| secret(p.key_name()).ok().flatten().is_some();
            Some(if !has(Provider::Nim) && has(Provider::OpenRouter) { Provider::OpenRouter } else { Provider::Nim })
        }
    }
}

fn endpoint_for(state: &AppState, provider: Provider, model: Option<String>) -> Result<Endpoint> {
    let key = secret(provider.key_name())?.ok_or_else(|| fail(format!("Add your {} key in Settings first.", provider.label())))?;
    let model = model.or_else(|| setting(state, provider.model_setting())).ok_or_else(|| fail(format!("Choose a {} model in Settings first.", provider.label())))?;
    Ok(Endpoint { base: provider.base().into(), key: Some(key), model: model.trim().into(), notify: None, fallbacks: Vec::new() })
}

/// Where the next question goes.
pub fn endpoint(app: &AppHandle) -> Result<Endpoint> {
    let state = app.state::<AppState>();
    let provider = active(&state).ok_or_else(|| fail("Choose OpenRouter or NVIDIA NIM in Settings to use the AI."))?;
    let mut ep = endpoint_for(&state, provider, None)?;
    ep.fallbacks = fallbacks_for(&state, provider, &ep, false);
    Ok(ep)
}

/// The model that looks at page pictures: the one chosen for that in Settings, else the chat model if it can see.
pub fn vision_endpoint(app: &AppHandle) -> Option<Endpoint> {
    let state = app.state::<AppState>();
    let provider = active(&state)?;
    let model = setting(&state, "vision_model").or_else(|| setting(&state, provider.model_setting()).filter(|m| looks_vision(m)))?;
    let mut ep = endpoint_for(&state, provider, Some(model)).ok()?;
    ep.fallbacks = fallbacks_for(&state, provider, &ep, true);
    Some(ep)
}

/// Other models of the same provider to try, for a single call only, when `primary` is busy or down. The provider is
/// never changed. `vision` limits them to models that can see.
fn fallbacks_for(state: &AppState, provider: Provider, primary: &Endpoint, vision: bool) -> Vec<Endpoint> {
    let wanted = match provider {
        Provider::OpenRouter => SUGGESTED_OPENROUTER,
        Provider::Nim => SUGGESTED_NIM,
    };
    wanted
        .iter()
        .filter(|(id, _, sees)| squash(id) != squash(&primary.model) && (!vision || *sees))
        .filter_map(|(id, _, _)| endpoint_for(state, provider, Some((*id).to_string())).ok())
        .take(2)
        .collect()
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ModelEntry {
    pub id: String,
    pub name: String,
    pub context: Option<u64>,
    pub vision: bool,
    pub free: bool,
}

/// Good starting choices: (id, name, can look at images).
const SUGGESTED_OPENROUTER: &[(&str, &str, bool)] = &[("z-ai/glm-5.3-flash", "GLM 5.3 Flash", false), ("google/gemma-3-4b-it", "Gemma 3 4B", true)];
const SUGGESTED_NIM: &[(&str, &str, bool)] = &[
    ("nvidia/nemotron-3.5-super-vl-120b-a12b", "Nemotron 3.5 Super VL 120B", true),
    ("nvidia/nemotron-3-nano-omni-30b-a3b-reasoning", "Nemotron 3 Nano Omni 30B", true),
    ("z-ai/glm-5.3-flash", "GLM 5.3 Flash", false),
    ("moonshotai/kimi-k3.1-pro", "Kimi K3.1 Pro", false),
];

fn squash(id: &str) -> String {
    id.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase()
}

/// The suggested models for a provider. A model the provider's list has is shown as the list has it (its real id
/// and what it can do); one the list does not show is still offered under the name it was given.
pub fn suggested(provider: Provider, list: &[ModelEntry]) -> Vec<ModelEntry> {
    let wanted = match provider {
        Provider::OpenRouter => SUGGESTED_OPENROUTER,
        Provider::Nim => SUGGESTED_NIM,
    };
    wanted
        .iter()
        .map(|(id, name, vision)| {
            let key = squash(id);
            let found = list.iter().find(|m| squash(&m.id) == key || squash(&m.id).trim_end_matches("free") == key);
            match found {
                Some(m) => ModelEntry { name: name.to_string(), vision: m.vision || *vision, ..m.clone() },
                None => ModelEntry { id: id.to_string(), name: name.to_string(), context: None, vision: *vision, free: false },
            }
        })
        .collect()
}

/// Does the name suggest a model that can look at pictures? (NVIDIA's list doesn't say.)
pub fn looks_vision(id: &str) -> bool {
    let id = id.to_lowercase();
    ["vision", "-vl", "vl-", "vila", "neva", "paligemma", "llava", "pixtral", "multimodal", "gemma-3", "llama-4", "gpt-4o", "gpt-4.1", "gpt-5", "gemini", "claude", "kosmos", "fuyu", "qwen2.5-vl", "qwen3-vl", "mistral-small-3", "mistral-medium", "nemotron-nano-vl", "omni", "kimi-k2.5", "kimi-k3", "glm-4v", "glm-4.5v", "glm-4.6v", "internvl", "phi-3.5-vision", "phi-4-multimodal"].iter().any(|k| id.contains(k))
}

/// NVIDIA's list holds more than chat models; leave out the rest.
fn is_chat_model(id: &str) -> bool {
    let id = id.to_lowercase();
    !["embed", "rerank", "retriev", "guard", "reward", "parse", "safety", "clip", "riva", "tts", "asr", "whisper", "diffusion", "sdxl", "flux", "cosmos", "bge-", "snowflake", "ocr", "nvolve", "calibration", "fastpitch", "maxine", "streampetr", "bevformer", "sparsedrive", "audio2", "usdcode"].iter().any(|k| id.contains(k))
}

pub fn parse_openrouter(json: &str) -> Vec<ModelEntry> {
    let Ok(v) = serde_json::from_str::<Value>(json) else { return Vec::new() };
    let mut out: Vec<ModelEntry> = v["data"].as_array().into_iter().flatten().filter_map(|m| {
        let id = m["id"].as_str()?.to_string();
        let outputs = m["architecture"]["output_modalities"].as_array();
        if outputs.is_some_and(|o| !o.iter().any(|x| x == "text")) {
            return None;
        }
        let vision = m["architecture"]["input_modalities"].as_array().is_some_and(|i| i.iter().any(|x| x == "image"));
        let free = ["prompt", "completion"].iter().all(|k| m["pricing"][k].as_str().is_some_and(|p| p.trim_start_matches('0').trim_start_matches('.').trim_matches('0').is_empty()));
        Some(ModelEntry { name: m["name"].as_str().unwrap_or(&id).to_string(), context: m["context_length"].as_u64(), vision, free, id })
    }).collect();
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

pub fn parse_nim(json: &str) -> Vec<ModelEntry> {
    let Ok(v) = serde_json::from_str::<Value>(json) else { return Vec::new() };
    let mut out: Vec<ModelEntry> = v["data"].as_array().into_iter().flatten().filter_map(|m| {
        let id = m["id"].as_str()?.to_string();
        is_chat_model(&id).then(|| ModelEntry { name: id.clone(), context: None, vision: looks_vision(&id), free: false, id })
    }).collect();
    out.sort_by(|a, b| a.id.to_lowercase().cmp(&b.id.to_lowercase()));
    out
}

/// The models a provider offers. OpenRouter's list is public; NVIDIA's needs the key.
pub async fn list_models(http: &reqwest::Client, provider: Provider) -> Result<Vec<ModelEntry>> {
    let mut req = http.get(format!("{}/models", provider.base()));
    if provider == Provider::Nim {
        let key = secret(provider.key_name())?.ok_or_else(|| fail("Save your NVIDIA key first, then the model list can be loaded."))?;
        req = req.bearer_auth(key);
    }
    let resp = req.send().await.map_err(|e| fail(format!("Couldn't reach {}: {e}", provider.label())))?;
    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();
    if status.as_u16() == 401 || status.as_u16() == 403 {
        return Err(fail(format!("{} refused the key. Check it in Settings.", provider.label())));
    }
    if !status.is_success() {
        return Err(fail(format!("{} answered with an error ({status}).", provider.label())));
    }
    let list = match provider {
        Provider::OpenRouter => parse_openrouter(&text),
        Provider::Nim => parse_nim(&text),
    };
    if list.is_empty() {
        return Err(fail(format!("{} sent no models.", provider.label())));
    }
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn openrouter_models_are_read_with_vision_and_price() {
        let j = r#"{"data":[
          {"id":"b/free-model:free","name":"Zed Free","context_length":32000,"architecture":{"input_modalities":["text"],"output_modalities":["text"]},"pricing":{"prompt":"0","completion":"0"}},
          {"id":"a/paid-vision","name":"Alpha Vision","context_length":128000,"architecture":{"input_modalities":["text","image"],"output_modalities":["text"]},"pricing":{"prompt":"0.000003","completion":"0.000015"}},
          {"id":"c/image-maker","name":"Painter","architecture":{"input_modalities":["text"],"output_modalities":["image"]},"pricing":{"prompt":"0","completion":"0"}}]}"#;
        let m = parse_openrouter(j);
        assert_eq!(m.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), vec!["a/paid-vision", "b/free-model:free"], "sorted by name, image makers left out");
        assert!(m[0].vision && !m[0].free && m[0].context == Some(128000));
        assert!(!m[1].vision && m[1].free);
    }

    #[test]
    fn nvidia_models_are_filtered_to_chat_models() {
        let j = r#"{"data":[{"id":"meta/llama-3.3-70b-instruct"},{"id":"nvidia/nv-embedqa-e5-v5"},{"id":"nvidia/llama-3.2-nv-rerankqa-1b-v2"},{"id":"meta/llama-3.2-90b-vision-instruct"},{"id":"nvidia/llama-3.1-nemoguard-8b-content-safety"},{"id":"deepseek-ai/deepseek-r1"}]}"#;
        let m = parse_nim(j);
        let ids: Vec<&str> = m.iter().map(|x| x.id.as_str()).collect();
        assert_eq!(ids, vec!["deepseek-ai/deepseek-r1", "meta/llama-3.2-90b-vision-instruct", "meta/llama-3.3-70b-instruct"]);
        assert!(m.iter().find(|x| x.id.contains("vision")).unwrap().vision);
        assert!(!m.iter().find(|x| x.id.contains("70b")).unwrap().vision);
        assert!(parse_nim("not json").is_empty());
    }

    #[test]
    fn suggestions_use_the_real_id_when_the_list_has_it() {
        let list = vec![ModelEntry { id: "z-ai/glm-5-3-flash".into(), name: "x".into(), context: Some(1000), vision: false, free: false }];
        let s = suggested(Provider::Nim, &list);
        assert_eq!(s.len(), 4);
        let glm = s.iter().find(|m| m.name == "GLM 5.3 Flash").unwrap();
        assert_eq!(glm.id, "z-ai/glm-5-3-flash", "matched without regard to dots and dashes");
        assert!(s.iter().find(|m| m.id.contains("super-vl")).unwrap().vision);
        assert!(looks_vision("nvidia/nemotron-3-nano-omni-30b-a3b-reasoning"));
    }

    #[test]
    fn providers_have_their_own_keys_and_settings() {
        assert_eq!(Provider::parse("nim"), Some(Provider::Nim));
        assert_eq!(Provider::parse("local"), None);
        assert_ne!(Provider::OpenRouter.key_name(), Provider::Nim.key_name());
        assert!(Provider::Nim.base().contains("nvidia"));
    }
}
