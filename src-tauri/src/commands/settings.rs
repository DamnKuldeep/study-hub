//! Plain settings live in the hub database. Secrets (API keys) go to the
//! operating system's credential store and are never sent back to the UI.

use crate::state::AppState;
use tauri::State;
use studyhub_core::{Error, Result};

const SETTING_KEYS: &[&str] = &["theme", "ai_mode", "openrouter_model", "nim_model", "vision_model", "whisper_model", "display_name"];
const SECRET_NAMES: &[&str] = &["youtube_api_key", "openrouter_api_key", "nvidia_api_key", "tinyfish_api_key", "exa_api_key"];
const SERVICE: &str = "study-hub";

fn check<'a>(allowed: &[&str], key: &'a str) -> Result<&'a str> {
    if allowed.contains(&key) { Ok(key) } else { Err(Error::Invalid(format!("Unknown setting \"{key}\"."))) }
}

fn entry(name: &str) -> Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, check(SECRET_NAMES, name)?).map_err(|e| Error::Invalid(e.to_string()))
}

/// Read a stored secret for use inside the app. Never exposed to the UI.
pub fn secret(name: &str) -> Result<Option<String>> {
    match entry(name)?.get_password() {
        Ok(v) if !v.is_empty() => Ok(Some(v)),
        Ok(_) | Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(Error::Invalid(e.to_string())),
    }
}

#[tauri::command]
pub fn get_setting(s: State<AppState>, key: String) -> Result<Option<String>> {
    s.with_hub(|h| h.setting(check(SETTING_KEYS, &key)?))
}

#[tauri::command]
pub fn set_setting(s: State<AppState>, key: String, value: String) -> Result<()> {
    s.with_hub(|h| h.set_setting(check(SETTING_KEYS, &key)?, &value))
}

#[tauri::command]
pub fn secret_set(name: String, value: String) -> Result<()> {
    entry(&name)?.set_password(value.trim()).map_err(|e| Error::Invalid(e.to_string()))
}

#[tauri::command]
pub fn secret_exists(name: String) -> Result<bool> {
    Ok(secret(&name)?.is_some())
}

#[tauri::command]
pub fn secret_clear(name: String) -> Result<()> {
    match entry(&name)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(Error::Invalid(e.to_string())),
    }
}
