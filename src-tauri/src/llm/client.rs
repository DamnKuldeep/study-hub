//! Talking to a model over the OpenAI-style API. The local engine and OpenRouter both speak it,
//! so everything above this file works the same with either.

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use studyhub_core::{Error, Result};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Message {
    /// "system", "user" or "assistant".
    pub role: String,
    pub content: String,
    /// Pictures (as data: addresses) shown to the model along with the text. Only for models that can see.
    #[serde(default, skip_serializing)]
    pub images: Vec<String>,
}

impl Message {
    pub fn new(role: &str, content: impl Into<String>) -> Self {
        Self { role: role.into(), content: content.into(), images: Vec::new() }
    }

    pub fn with_images(mut self, images: Vec<String>) -> Self {
        self.images = images;
        self
    }
}

/// The messages as the API wants them: plain text, or text plus pictures.
fn wire(messages: &[Message]) -> Vec<Value> {
    messages
        .iter()
        .map(|m| {
            if m.images.is_empty() {
                return json!({ "role": m.role, "content": m.content });
            }
            let mut parts = vec![json!({ "type": "text", "text": m.content })];
            parts.extend(m.images.iter().map(|u| json!({ "type": "image_url", "image_url": { "url": u } })));
            json!({ "role": m.role, "content": parts })
        })
        .collect()
}

/// Reasoning models write their thinking between <think> tags before the answer. The thinking is dropped, even
/// when a tag arrives split across two pieces of the stream.
#[derive(Default)]
pub struct ThinkFilter {
    inside: bool,
    held: String,
    emitted: bool,
}

impl ThinkFilter {
    const OPEN: &'static str = "<think>";
    const CLOSE: &'static str = "</think>";

    /// How much of the end of `s` could be the start of `tag` (so it must wait for the next piece).
    fn partial(s: &str, tag: &str) -> usize {
        (1..tag.len().min(s.len() + 1)).rev().find(|n| s.is_char_boundary(s.len() - n) && s.ends_with(&tag[..*n])).unwrap_or(0)
    }

    pub fn feed(&mut self, piece: &str) -> String {
        self.held.push_str(piece);
        let mut out = String::new();
        loop {
            if self.inside {
                match self.held.find(Self::CLOSE) {
                    Some(i) => {
                        self.held = self.held[i + Self::CLOSE.len()..].trim_start_matches('\n').to_string();
                        self.inside = false;
                    }
                    None => {
                        let keep = Self::partial(&self.held, Self::CLOSE);
                        self.held = self.held[self.held.len() - keep..].to_string();
                        break;
                    }
                }
            } else {
                let open = self.held.find(Self::OPEN);
                let close = self.held.find(Self::CLOSE);
                match (open, close) {
                    // an answer that starts with the end of thinking: everything so far was thinking
                    (o, Some(c)) if !self.emitted && o.is_none_or(|o| c < o) => {
                        self.held = self.held[c + Self::CLOSE.len()..].trim_start_matches('\n').to_string();
                    }
                    (Some(o), _) => {
                        out.push_str(&self.held[..o]);
                        self.held = self.held[o + Self::OPEN.len()..].to_string();
                        self.inside = true;
                    }
                    _ => {
                        let keep = Self::partial(&self.held, Self::OPEN).max(if self.emitted { 0 } else { Self::partial(&self.held, Self::CLOSE) });
                        let cut = self.held.len() - keep;
                        out.push_str(&self.held[..cut]);
                        self.held = self.held[cut..].to_string();
                        break;
                    }
                }
            }
        }
        if !out.is_empty() {
            self.emitted = true;
        }
        out
    }

    /// The end of the stream: whatever was waiting is part of the answer unless it was still thinking.
    pub fn finish(&mut self) -> String {
        let rest = if self.inside { String::new() } else { std::mem::take(&mut self.held) };
        self.held.clear();
        rest
    }
}

/// Told about things the person would otherwise wonder about, such as waiting for a busy server.
#[derive(Clone)]
pub struct Notify(pub std::sync::Arc<dyn Fn(String) + Send + Sync>);

impl std::fmt::Debug for Notify {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Notify")
    }
}

#[derive(Debug, Clone)]
pub struct Endpoint {
    /// Up to and including "/v1", with no trailing slash.
    pub base: String,
    pub key: Option<String>,
    pub model: String,
    pub notify: Option<Notify>,
    /// Other models to use, for one call only, if this one is busy or down. Their own fallbacks are not used.
    pub fallbacks: Vec<Endpoint>,
}

#[derive(Debug, Clone, Copy)]
pub struct Options {
    pub temperature: f32,
    pub max_tokens: u32,
    /// Ask the server to answer with valid JSON (an object).
    pub json: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self { temperature: 0.3, max_tokens: 1024, json: false }
    }
}

fn fail(msg: impl Into<String>) -> Error {
    Error::Invalid(msg.into())
}

fn request(http: &reqwest::Client, ep: &Endpoint, path: &str, body: &Value) -> reqwest::RequestBuilder {
    let mut req = http.post(format!("{}{path}", ep.base)).json(body);
    if let Some(key) = ep.key.as_deref().filter(|k| !k.is_empty()) {
        req = req.bearer_auth(key);
    }
    if ep.base.contains("openrouter.ai") {
        req = req.header("HTTP-Referer", "https://github.com/study-hub").header("X-Title", "Study Hub");
    }
    req
}

/// What the server said went wrong, including which provider OpenRouter passed the request to.
fn detail_of(text: &str) -> String {
    let v = serde_json::from_str::<Value>(text).ok();
    let Some(v) = v else { return text.chars().take(200).collect() };
    let message = v.pointer("/error/message").or_else(|| v.get("message")).and_then(Value::as_str).unwrap_or("");
    let raw = v.pointer("/error/metadata/raw").and_then(Value::as_str).unwrap_or("");
    let provider = v.pointer("/error/metadata/provider_name").and_then(Value::as_str);
    let mut out = message.to_string();
    if !raw.is_empty() {
        let raw: String = raw.chars().take(200).collect();
        out = format!("{out} ({raw})");
    }
    match provider {
        Some(p) => format!("{out} [provider: {p}]"),
        None => out,
    }
}

/// True when the failure is the provider being busy or down, so another model may well work right now.
pub fn is_busy(e: &Error) -> bool {
    let m = e.to_string();
    m.contains("busy or temporarily down") || m.contains("rate-limiting")
}

/// A readable message for a failed call.
fn describe(status: u16, text: &str) -> String {
    let detail = detail_of(text);
    match status {
        401 | 403 => "The API key was refused. Check it in Settings.".to_string(),
        402 => format!("Not enough credit for this model. {detail}"),
        404 => format!("The model wasn't found. {detail}"),
        429 => format!("The model is rate-limiting requests, even after retrying. {detail} Wait a minute, or choose another model in Settings."),
        502 | 503 | 504 => format!("The model's server is busy or temporarily down ({status}), even after trying again. {detail} This is on the provider's side and usually clears within a minute; try again, or pick another model in Settings."),
        code => format!("The model answered with an error ({code}). {detail}"),
    }
}

async fn explain(resp: reqwest::Response) -> Error {
    let status = resp.status().as_u16();
    fail(describe(status, &resp.text().await.unwrap_or_default()))
}

/// Retries after a rate limit or a busy server: how long to wait, or None to give up.
fn retry_wait(status: u16, retry_after: Option<u64>, attempt: u32, tries: u32) -> Option<std::time::Duration> {
    if !matches!(status, 429 | 502 | 503 | 504) || attempt + 1 >= tries {
        return None;
    }
    let secs = retry_after.unwrap_or(2u64 << attempt).clamp(1, 20); // 2, 4, 8 seconds unless the server says otherwise
    Some(std::time::Duration::from_secs(secs))
}

/// Send a request, trying again (patiently, and stopping if cancelled) when the server is busy or rate-limiting.
async fn send(http: &reqwest::Client, ep: &Endpoint, path: &str, body: &Value, cancel: &AtomicBool, tries: u32) -> Result<reqwest::Response> {
    let mut attempt = 0;
    loop {
        let resp = request(http, ep, path, body).send().await.map_err(|e| fail(format!("Couldn't reach the model: {e}")))?;
        let status = resp.status().as_u16();
        let after = resp.headers().get("retry-after").and_then(|v| v.to_str().ok()).and_then(|v| v.trim().parse::<u64>().ok());
        let Some(wait) = retry_wait(status, after, attempt, tries).filter(|_| !resp.status().is_success()) else { return Ok(resp) };
        if let Some(n) = &ep.notify {
            let why = if status == 429 { "is rate-limiting requests".to_string() } else { format!("is busy ({status})") };
            (n.0)(format!("The model {why}. Trying again in {} s (attempt {} of {tries})…", wait.as_secs(), attempt + 2));
        }
        let mut waited = std::time::Duration::ZERO;
        while waited < wait {
            if cancel.load(Ordering::Relaxed) {
                return Ok(resp);
            }
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
            waited += std::time::Duration::from_millis(250);
        }
        attempt += 1;
        if let Some(n) = &ep.notify {
            (n.0)(String::new());
        }
    }
}

/// What one line of a streamed answer says.
enum Line {
    Text(String),
    Done,
    Skip,
}

/// Reads one line: what it says, and the reason the model gave for stopping if this line carries one.
fn read_line(line: &str) -> Result<(Line, Option<String>)> {
    let Some(data) = line.strip_prefix("data:") else { return Ok((Line::Skip, None)) };
    let data = data.trim();
    if data == "[DONE]" {
        return Ok((Line::Done, None));
    }
    let Ok(v) = serde_json::from_str::<Value>(data) else { return Ok((Line::Skip, None)) };
    if let Some(msg) = v.pointer("/error/message").and_then(Value::as_str) {
        return Err(fail(format!("The model reported a problem: {msg}")));
    }
    let finish = v.pointer("/choices/0/finish_reason").and_then(Value::as_str).map(str::to_string);
    Ok((
        match v.pointer("/choices/0/delta/content").and_then(Value::as_str) {
            Some(t) if !t.is_empty() => Line::Text(t.to_string()),
            _ => Line::Skip,
        },
        finish,
    ))
}

/// An answer, and whether the model stopped only because it ran out of room.
pub struct Streamed {
    pub text: String,
    pub cut_off: bool,
}

/// Ask for an answer and receive it piece by piece. Returns the full text. If `cancel` is set the
/// stream stops and what has arrived so far is returned.
pub async fn chat_stream(http: &reqwest::Client, ep: &Endpoint, messages: &[Message], opts: Options, cancel: &AtomicBool, on_text: impl FnMut(&str)) -> Result<String> {
    Ok(chat_stream_ex(http, ep, messages, opts, cancel, on_text).await?.text)
}

/// Like `chat_stream`, and also says whether the answer was cut off by the length limit.
pub async fn chat_stream_ex(
    http: &reqwest::Client,
    ep: &Endpoint,
    messages: &[Message],
    opts: Options,
    cancel: &AtomicBool,
    mut on_text: impl FnMut(&str),
) -> Result<Streamed> {
    // The chosen model first, then the others, with any that failed a moment ago tried last.
    let mut all: Vec<Endpoint> = std::iter::once(ep.clone()).chain(ep.fallbacks.iter().cloned()).collect();
    for c in &mut all {
        c.fallbacks = Vec::new();
        c.notify = ep.notify.clone();
    }
    all.sort_by_key(|c| is_down(c)); // stable: the order above is kept within each group
    let mut last = None;
    for i in 0..all.len() {
        let c = &all[i];
        // Only the last choice waits patiently; the others are given up on quickly so the next one can be tried.
        let tries = if i + 1 == all.len() { 4 } else { 2 };
        let mut spoke = false;
        let outcome = stream_once(http, c, messages, opts, cancel, &mut |t: &str| {
            spoke = true;
            on_text(t)
        }, tries).await;
        match outcome {
            Ok(done) => {
                mark_up(c);
                return Ok(done);
            }
            Err(e) if is_busy(&e) && !spoke && !cancel.load(Ordering::Relaxed) && i + 1 < all.len() => {
                mark_down(c);
                if let Some(n) = &ep.notify {
                    (n.0)(format!("{} is busy. Trying {} instead…", c.model, all[i + 1].model));
                }
                last = Some(e);
            }
            Err(e) => {
                if is_busy(&e) {
                    mark_down(c);
                }
                return Err(e);
            }
        }
    }
    Err(last.unwrap_or_else(|| fail("No model is chosen.")))
}

/// Models that were busy or down a moment ago, so the next call does not start with them.
static DOWN: std::sync::Mutex<Vec<(String, std::time::Instant)>> = std::sync::Mutex::new(Vec::new());
const DOWN_FOR: std::time::Duration = std::time::Duration::from_secs(300);

fn key_of(ep: &Endpoint) -> String {
    format!("{}|{}", ep.base, ep.model)
}
fn mark_down(ep: &Endpoint) {
    let mut d = DOWN.lock().unwrap();
    let k = key_of(ep);
    d.retain(|(m, t)| *m != k && t.elapsed() < DOWN_FOR);
    d.push((k, std::time::Instant::now()));
}
fn mark_up(ep: &Endpoint) {
    let k = key_of(ep);
    DOWN.lock().unwrap().retain(|(m, _)| *m != k);
}
fn is_down(ep: &Endpoint) -> bool {
    let k = key_of(ep);
    DOWN.lock().unwrap().iter().any(|(m, t)| *m == k && t.elapsed() < DOWN_FOR)
}

async fn stream_once<F: FnMut(&str)>(
    http: &reqwest::Client,
    ep: &Endpoint,
    messages: &[Message],
    opts: Options,
    cancel: &AtomicBool,
    on_text: &mut F,
    tries: u32,
) -> Result<Streamed> {
    let mut body = json!({ "model": ep.model, "messages": wire(messages), "stream": true, "temperature": opts.temperature, "max_tokens": opts.max_tokens });
    if opts.json {
        body["response_format"] = json!({ "type": "json_object" });
    }
    let resp = send(http, ep, "/chat/completions", &body, cancel, tries).await?;
    if !resp.status().is_success() {
        return Err(explain(resp).await);
    }
    let mut stream = resp.bytes_stream();
    let mut pending: Vec<u8> = Vec::new();
    let mut full = String::new();
    let mut think = ThinkFilter::default();
    let mut cut_off = false;
    'read: while let Some(chunk) = stream.next().await {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        pending.extend_from_slice(&chunk.map_err(|e| fail(format!("The answer was cut off: {e}")))?);
        // Only whole lines are read, so a character split across two network pieces stays intact.
        while let Some(end) = pending.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = pending.drain(..=end).collect();
            let (read, finish) = read_line(String::from_utf8_lossy(&line).trim())?;
            if finish.as_deref() == Some("length") {
                cut_off = true;
            }
            match read {
                Line::Text(t) => {
                    let shown = think.feed(&t);
                    if !shown.is_empty() {
                        on_text(&shown);
                        full.push_str(&shown);
                    }
                }
                Line::Done => break 'read,
                Line::Skip => {}
            }
        }
    }
    let rest = think.finish();
    if !rest.is_empty() {
        on_text(&rest);
        full.push_str(&rest);
    }
    Ok(Streamed { text: full, cut_off })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// Answers each connection with the given pieces, written separately with a pause, then closes.
    fn serve(status: &str, content_type: &str, pieces: Vec<Vec<u8>>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let (status, content_type) = (status.to_string(), content_type.to_string());
        std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut buf = [0u8; 8192];
            let _ = s.read(&mut buf);
            let head = format!("HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nConnection: close\r\n\r\n");
            s.write_all(head.as_bytes()).unwrap();
            for p in pieces {
                s.write_all(&p).unwrap();
                s.flush().unwrap();
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
        });
        format!("http://{addr}/v1")
    }

    /// A server that answers every one of its next `n` requests with the same error.
    fn serve_errors(status: &str, n: usize) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let status = status.to_string();
        std::thread::spawn(move || {
            for _ in 0..n {
                let Ok((mut s, _)) = listener.accept() else { return };
                let mut buf = [0u8; 8192];
                let _ = s.read(&mut buf);
                let _ = s.write_all(format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}").as_bytes());
            }
        });
        format!("http://{addr}/v1")
    }

    #[tokio::test]
    async fn a_busy_model_is_swapped_for_another_for_that_one_call() {
        let busy = serve_errors("503 Service Unavailable", 2);
        let good = serve("200 OK", "text/event-stream", vec![sse("hello"), b"data: [DONE]\n\n".to_vec()]);
        let mut first = ep(busy);
        first.model = "down-model".into();
        let mut second = ep(good);
        second.model = "other-model".into();
        first.fallbacks = vec![second];
        let got = chat_stream(&reqwest::Client::new(), &first, &[], Options::default(), &AtomicBool::new(false), |_| {}).await.unwrap();
        assert_eq!(got, "hello");
        assert!(is_down(&first), "the busy model is skipped for the next few minutes");
    }

    fn ep(base: String) -> Endpoint {
        Endpoint { base, key: Some("k".into()), model: "m".into(), notify: None, fallbacks: Vec::new() }
    }

    fn sse(text: &str) -> Vec<u8> {
        format!("data: {{\"choices\":[{{\"delta\":{{\"content\":{}}}}}]}}\n\n", serde_json::to_string(text).unwrap()).into_bytes()
    }

    #[test]
    fn a_stop_because_of_length_is_told_apart_from_a_finished_answer() {
        let (line, finish) = read_line(r#"data: {"choices":[{"delta":{"content":"x"},"finish_reason":"length"}]}"#).unwrap();
        assert!(matches!(line, Line::Text(t) if t == "x") && finish.as_deref() == Some("length"));
        let (_, finish) = read_line(r#"data: {"choices":[{"delta":{},"finish_reason":"stop"}]}"#).unwrap();
        assert_eq!(finish.as_deref(), Some("stop"));
        let (_, finish) = read_line(r#"data: {"choices":[{"delta":{"content":"y"},"finish_reason":null}]}"#).unwrap();
        assert_eq!(finish, None);
    }

    #[tokio::test]
    async fn streams_text_even_when_pieces_split_lines_and_characters() {
        let a = sse("Hel");
        let b = sse("lo wörld ✓");
        // Cut the second event in the middle of the multi-byte "ö", and the first in the middle of a line.
        let cut = b.iter().position(|x| *x == 0xC3).unwrap() + 1;
        let pieces = vec![a[..10].to_vec(), a[10..].to_vec(), b[..cut].to_vec(), b[cut..].to_vec(), b"data: [DONE]\n\n".to_vec(), sse("ignored")];
        let base = serve("200 OK", "text/event-stream", pieces);
        let mut seen = Vec::new();
        let full = chat_stream(&reqwest::Client::new(), &ep(base), &[Message::new("user", "hi")], Options::default(), &AtomicBool::new(false), |t| seen.push(t.to_string())).await.unwrap();
        assert_eq!(full, "Hello wörld ✓");
        assert_eq!(seen.concat(), full);
    }

    #[tokio::test]
    async fn explains_failures_in_plain_words() {
        let base = serve("401 Unauthorized", "application/json", vec![br#"{"error":{"message":"bad key"}}"#.to_vec()]);
        let err = chat_stream(&reqwest::Client::new(), &ep(base), &[], Options::default(), &AtomicBool::new(false), |_| {}).await.unwrap_err();
        assert!(err.to_string().contains("API key was refused"), "{err}");
        let base = serve("402 Payment Required", "application/json", vec![br#"{"error":{"message":"out of credits"}}"#.to_vec()]);
        let err = chat_stream(&reqwest::Client::new(), &ep(base), &[], Options::default(), &AtomicBool::new(false), |_| {}).await.unwrap_err();
        assert!(err.to_string().contains("out of credits"), "{err}");
        let base = serve("200 OK", "text/event-stream", vec![b"data: {\"error\":{\"message\":\"model crashed\"}}\n\n".to_vec()]);
        let err = chat_stream(&reqwest::Client::new(), &ep(base), &[], Options::default(), &AtomicBool::new(false), |_| {}).await.unwrap_err();
        assert!(err.to_string().contains("model crashed"), "{err}");
    }

    #[test]
    fn thinking_is_dropped_even_when_tags_are_split() {
        let run = |pieces: &[&str]| {
            let mut f = ThinkFilter::default();
            let mut out: String = pieces.iter().map(|p| f.feed(p)).collect();
            out.push_str(&f.finish());
            out
        };
        assert_eq!(run(&["<think>hmm, let me see</think>\n\nThe answer is 4."]), "The answer is 4.");
        assert_eq!(run(&["<thi", "nk>reason", "ing</th", "ink>Done ", "now <b", "old>"]), "Done now <bold>");
        assert_eq!(run(&["plain text ", "with < and > signs"]), "plain text with < and > signs");
        assert_eq!(run(&["thinking without an opening tag</think>Final."]), "Final.");
        assert_eq!(run(&["<think>never closed"]), "", "an unfinished thought is not an answer");
        assert_eq!(run(&["ünï <thi", "ngs>"]), "ünï <things>");
    }

    #[test]
    fn pictures_travel_as_parts() {
        let w = wire(&[Message::new("user", "what is this?").with_images(vec!["data:image/png;base64,AAA".into()]), Message::new("user", "plain")]);
        assert_eq!(w[0]["content"][1]["image_url"]["url"], "data:image/png;base64,AAA");
        assert_eq!(w[1]["content"], "plain");
    }

    #[test]
    fn rate_limits_are_retried_patiently_and_explained_with_the_providers_words() {
        use std::time::Duration;
        assert_eq!(retry_wait(429, None, 0, 4), Some(Duration::from_secs(2)));
        assert_eq!(retry_wait(429, None, 2, 4), Some(Duration::from_secs(8)));
        assert_eq!(retry_wait(429, Some(5), 0, 4), Some(Duration::from_secs(5)));
        assert_eq!(retry_wait(429, Some(600), 0, 4), Some(Duration::from_secs(20)), "never waits minutes");
        assert_eq!(retry_wait(429, None, 3, 4), None, "gives up after a few tries");
        assert_eq!(retry_wait(401, None, 0, 4), None);
        assert_eq!(retry_wait(404, None, 0, 4), None);
        let body = r#"{"error":{"message":"Provider returned error","code":429,"metadata":{"raw":"model is temporarily rate-limited upstream","provider_name":"Google"}}}"#;
        let said = describe(429, body);
        assert!(said.contains("temporarily rate-limited upstream") && said.contains("provider: Google"), "{said}");
    }

    #[tokio::test]
    async fn a_busy_server_is_tried_again() {
        // first answer: 429 with "retry-after: 1"; second: a real answer
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for n in 0..2 {
                let (mut s, _) = listener.accept().unwrap();
                let mut buf = [0u8; 8192];
                let _ = s.read(&mut buf);
                let reply = if n == 0 {
                    "HTTP/1.1 429 Too Many Requests\r\nRetry-After: 1\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n{\"error\":{\"message\":\"slow down\"}}".to_string()
                } else {
                    format!("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n{}data: [DONE]\n\n", String::from_utf8(sse("fine")).unwrap())
                };
                s.write_all(reply.as_bytes()).unwrap();
            }
        });
        let full = chat_stream(&reqwest::Client::new(), &ep(format!("http://{addr}/v1")), &[Message::new("user", "hi")], Options::default(), &AtomicBool::new(false), |_| {}).await.unwrap();
        assert_eq!(full, "fine");
    }

    #[tokio::test]
    async fn stops_when_cancelled() {
        let base = serve("200 OK", "text/event-stream", vec![sse("one"), sse("two"), sse("three")]);
        let full = chat_stream(&reqwest::Client::new(), &ep(base), &[], Options::default(), &AtomicBool::new(true), |_| {}).await.unwrap();
        assert_eq!(full, "");
    }

    #[test]
    fn a_busy_server_is_told_apart_from_a_real_error() {
        assert!(is_busy(&fail(describe(503, "{}"))));
        assert!(is_busy(&fail(describe(429, "{}"))));
        assert!(!is_busy(&fail(describe(401, "{}"))));
        assert!(!is_busy(&fail(describe(404, "{}"))));
    }
}
