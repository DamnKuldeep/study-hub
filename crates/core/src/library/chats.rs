//! Saved conversations with the AI.

use crate::knowledge::Scope;
use crate::util::{new_id, now};
use crate::{Error, Result};
use rusqlite::{params, Connection, Row};
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Chat {
    pub id: String,
    pub title: String,
    pub scope: Scope,
    pub summary: String,
    pub summary_upto: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ChatMessage {
    pub id: String,
    pub chat_id: String,
    pub ord: i64,
    pub role: String,
    pub content: String,
    /// JSON text: the passages used and the steps taken.
    pub extra: String,
    pub created_at: i64,
}

const CHAT: &str = "SELECT id, title, scope, summary, summary_upto, updated_at FROM chats";

fn chat(r: &Row) -> rusqlite::Result<Chat> {
    let scope: String = r.get(2)?;
    Ok(Chat { id: r.get(0)?, title: r.get(1)?, scope: serde_json::from_str(&scope).unwrap_or_default(), summary: r.get(3)?, summary_upto: r.get(4)?, updated_at: r.get(5)? })
}

pub fn create(conn: &Connection, scope: &Scope) -> Result<Chat> {
    let (id, t) = (new_id(), now());
    let json = serde_json::to_string(scope).map_err(|e| Error::Invalid(e.to_string()))?;
    conn.execute(
        "INSERT INTO chats(id, title, scope, scope_key, created_at, updated_at) VALUES (?1, 'New chat', ?2, ?3, ?4, ?4)",
        params![id, json, scope.key(), t],
    )?;
    get(conn, &id)
}

pub fn get(conn: &Connection, id: &str) -> Result<Chat> {
    conn.query_row(&format!("{CHAT} WHERE id = ?1"), params![id], chat).map_err(|_| Error::NotFound("That chat no longer exists.".into()))
}

/// Newest first. A chat nobody has said anything in yet is not listed.
pub fn list(conn: &Connection) -> Result<Vec<Chat>> {
    let mut stmt = conn.prepare(&format!("{CHAT} WHERE EXISTS (SELECT 1 FROM messages m WHERE m.chat_id = chats.id) ORDER BY updated_at DESC, rowid DESC"))?;
    let rows = stmt.query_map([], chat)?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// The most recent chat about exactly this scope that already has something in it.
pub fn latest_for(conn: &Connection, scope: &Scope) -> Result<Option<Chat>> {
    let sql = format!("{CHAT} WHERE scope_key = ?1 AND EXISTS (SELECT 1 FROM messages m WHERE m.chat_id = chats.id) ORDER BY updated_at DESC, rowid DESC LIMIT 1");
    Ok(conn.query_row(&sql, params![scope.key()], chat).ok())
}

pub fn rename(conn: &Connection, id: &str, title: &str) -> Result<()> {
    let title = title.trim();
    if title.is_empty() {
        return Err(Error::Invalid("A chat needs a name.".into()));
    }
    conn.execute("UPDATE chats SET title = ?2 WHERE id = ?1", params![id, title.chars().take(120).collect::<String>()])?;
    Ok(())
}

pub fn set_scope(conn: &Connection, id: &str, scope: &Scope) -> Result<()> {
    let json = serde_json::to_string(scope).map_err(|e| Error::Invalid(e.to_string()))?;
    conn.execute("UPDATE chats SET scope = ?2, scope_key = ?3 WHERE id = ?1", params![id, json, scope.key()])?;
    Ok(())
}

pub fn delete(conn: &Connection, id: &str) -> Result<()> {
    conn.execute("DELETE FROM chats WHERE id = ?1", params![id])?;
    Ok(())
}

pub fn set_summary(conn: &Connection, id: &str, summary: &str, upto: i64) -> Result<()> {
    conn.execute("UPDATE chats SET summary = ?2, summary_upto = ?3 WHERE id = ?1", params![id, summary, upto])?;
    Ok(())
}

pub fn messages(conn: &Connection, chat: &str) -> Result<Vec<ChatMessage>> {
    let mut stmt = conn.prepare("SELECT id, chat_id, ord, role, content, extra, created_at FROM messages WHERE chat_id = ?1 ORDER BY ord")?;
    let rows = stmt.query_map(params![chat], |r| {
        Ok(ChatMessage { id: r.get(0)?, chat_id: r.get(1)?, ord: r.get(2)?, role: r.get(3)?, content: r.get(4)?, extra: r.get(5)?, created_at: r.get(6)? })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

pub fn add_message(conn: &Connection, chat: &str, role: &str, content: &str, extra: &str) -> Result<ChatMessage> {
    let id = new_id();
    let t = now();
    conn.execute(
        "INSERT INTO messages(id, chat_id, ord, role, content, extra, created_at)
         VALUES (?1, ?2, (SELECT COALESCE(MAX(ord) + 1, 0) FROM messages WHERE chat_id = ?2), ?3, ?4, ?5, ?6)",
        params![id, chat, role, content, extra, t],
    )?;
    // The first question names the chat.
    if role == "user" {
        let title: String = content.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(60).collect();
        conn.execute("UPDATE chats SET title = ?2 WHERE id = ?1 AND title = 'New chat'", params![chat, title])?;
    }
    conn.execute("UPDATE chats SET updated_at = ?2 WHERE id = ?1", params![chat, t])?;
    Ok(conn.query_row("SELECT id, chat_id, ord, role, content, extra, created_at FROM messages WHERE id = ?1", params![id], |r| {
        Ok(ChatMessage { id: r.get(0)?, chat_id: r.get(1)?, ord: r.get(2)?, role: r.get(3)?, content: r.get(4)?, extra: r.get(5)?, created_at: r.get(6)? })
    })?)
}

pub fn update_message(conn: &Connection, id: &str, content: &str, extra: &str) -> Result<()> {
    conn.execute("UPDATE messages SET content = ?2, extra = ?3 WHERE id = ?1", params![id, content, extra])?;
    Ok(())
}

pub fn delete_message(conn: &Connection, id: &str) -> Result<()> {
    conn.execute("DELETE FROM messages WHERE id = ?1", params![id])?;
    Ok(())
}
