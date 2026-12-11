//! Looking things up on the web: search (TinyFish or Exa if you added a key, otherwise DuckDuckGo), read the best pages
//! (plain fetch first, a reader service for pages that need a browser), and cut them into passages to cite.

use super::quota::{self, Failure, Quota, Source};
use crate::commands::settings::secret;
use crate::state::AppState;
use futures_util::stream::{self, StreamExt};
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use studyhub_core::knowledge::chunk;
use studyhub_core::knowledge::Passage;
use studyhub_core::{Error, Result};
use tauri::{AppHandle, Manager};

const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 Safari/537.36 StudyHub";
const PAGES: usize = 3;
const MAX_BODY: usize = 1_500_000;
const CACHE_SECONDS: i64 = 24 * 3600;
const PASSAGES: usize = 8;

fn fail(msg: impl Into<String>) -> Error {
    Error::Invalid(msg.into())
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub title: String,
    pub url: String,
    pub snippet: String,
}

// ---- reading HTML without a parser: good enough for search results and article text ----

pub fn decode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest.find(';').filter(|e| *e <= 9) else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let ent = &rest[1..end];
        let ch = match ent {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" | "#39" | "#x27" => Some('\''),
            "nbsp" => Some(' '),
            e if e.starts_with("#x") => u32::from_str_radix(&e[2..], 16).ok().and_then(char::from_u32),
            e if e.starts_with('#') => e[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match ch {
            Some(c) => out.push(c),
            None => out.push_str(&rest[..=end]),
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

pub fn strip_tags(html: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => { in_tag = false; out.push(' '); }
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    decode_entities(&out).split_whitespace().collect::<Vec<_>>().join(" ")
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(if b[i] == b'+' { b' ' } else { b[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn attr(tag: &str, name: &str) -> Option<String> {
    let key = format!("{name}=\"");
    let start = tag.find(&key)? + key.len();
    let end = tag[start..].find('"')? + start;
    Some(decode_entities(&tag[start..end]))
}

/// DuckDuckGo's own redirect link → the real address.
fn real_url(href: &str) -> Option<String> {
    let href = href.trim();
    let url = match href.split_once("uddg=") {
        Some((_, rest)) => percent_decode(rest.split('&').next().unwrap_or("")),
        None => href.trim_start_matches("//").to_string(),
    };
    let url = if url.starts_with("http") { url } else { format!("https://{url}") };
    (url.starts_with("http") && !url.contains("duckduckgo.com")).then_some(url)
}

pub fn parse_duckduckgo(html: &str) -> Vec<Hit> {
    let mut hits = Vec::new();
    let mut from = 0;
    while let Some(i) = html[from..].find("class=\"result__a\"") {
        let at = from + i;
        let tag_start = html[..at].rfind("<a").unwrap_or(at);
        let tag_end = html[at..].find('>').map(|e| at + e).unwrap_or(at);
        let tag = &html[tag_start..=tag_end.min(html.len() - 1)];
        let inner_end = html[tag_end..].find("</a>").map(|e| tag_end + e).unwrap_or(html.len());
        let title = strip_tags(&html[tag_end + 1..inner_end]);
        from = inner_end;
        let next_result = html[from..].find("class=\"result__a\"").map(|n| from + n).unwrap_or(html.len());
        let snippet = html[from..next_result].find("class=\"result__snippet\"").and_then(|s| {
            let s = from + s;
            let open = html[s..].find('>')? + s + 1;
            let close = html[open..].find("</a>")? + open;
            Some(strip_tags(&html[open..close]))
        }).unwrap_or_default();
        if let (Some(url), false) = (attr(tag, "href").and_then(|h| real_url(&h)), title.is_empty()) {
            hits.push(Hit { title, url, snippet });
        }
    }
    hits
}

/// Remove `<tag ...> ... </tag>` blocks (scripts, menus and the like).
fn drop_blocks(html: &str, tag: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let (open, close) = (format!("<{tag}"), format!("</{tag}>"));
    let mut out = String::with_capacity(html.len());
    let mut at = 0;
    while let Some(s) = lower[at..].find(&open).map(|p| p + at) {
        // make sure it is this tag and not a longer name (<nav vs <navigation>)
        let after = lower.as_bytes().get(s + open.len()).copied().unwrap_or(b'>');
        if !(after == b'>' || after == b' ' || after == b'\n' || after == b'\t' || after == b'/') {
            out.push_str(&html[at..s + open.len()]);
            at = s + open.len();
            continue;
        }
        out.push_str(&html[at..s]);
        at = match lower[s..].find(&close) { Some(e) => s + e + close.len(), None => html.len() };
    }
    out.push_str(&html[at..]);
    out
}

fn inside(html: &str, tag: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let s = lower.find(&format!("<{tag}"))?;
    let e = lower[s..].find(&format!("</{tag}>")).map(|e| s + e)?;
    Some(html[s..e].to_string())
}

/// The readable text of a web page and its title.
pub fn page_text(html: &str) -> (String, String) {
    let title = inside(html, "title").map(|t| strip_tags(&t)).unwrap_or_default();
    let mut body = html.to_string();
    for t in ["script", "style", "noscript", "svg", "nav", "header", "footer", "aside", "form", "iframe"] {
        body = drop_blocks(&body, t);
    }
    // comments
    while let Some(s) = body.find("<!--") {
        let e = body[s..].find("-->").map(|e| s + e + 3).unwrap_or(body.len());
        body.replace_range(s..e, "");
    }
    let main = inside(&body, "article").filter(|a| strip_tags(a).len() > 600).or_else(|| inside(&body, "main")).unwrap_or(body);
    let mut spaced = main;
    for t in ["</p>", "</div>", "</li>", "</h1>", "</h2>", "</h3>", "</h4>", "</tr>", "<br>", "<br/>", "<br />"] {
        spaced = spaced.replace(t, &format!("{t}\n"));
    }
    let text: Vec<String> = decode_entities(&spaced.lines().map(strip_tags).filter(|l| l.chars().count() >= 30).collect::<Vec<_>>().join("\n")).lines().map(String::from).collect();
    (title, text.join("\n"))
}

// ---- network ----

/// DuckDuckGo sometimes answers an automated search with a "prove you're human" page instead of results.
pub fn is_challenge(html: &str) -> bool {
    html.contains("anomaly-modal") || html.contains("challenge-form")
}

/// Wikipedia's own search interface, which is made for programs. Only encyclopedic questions get answers from it.
pub fn parse_wikipedia(json: &str) -> Vec<Hit> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else { return Vec::new() };
    v["query"]["search"].as_array().into_iter().flatten().filter_map(|r| {
        let title = r["title"].as_str()?.to_string();
        let mut url = reqwest::Url::parse("https://en.wikipedia.org/wiki/").ok()?;
        url.path_segments_mut().ok()?.pop_if_empty().push(&title.replace(' ', "_"));
        Some(Hit { title, url: url.to_string(), snippet: strip_tags(r["snippet"].as_str().unwrap_or("")) })
    }).collect()
}

async fn wikipedia(http: &reqwest::Client, query: &str, n: usize) -> Vec<Hit> {
    let limit = n.to_string();
    // search operators (site:, quotes) mean nothing to Wikipedia
    let plain: String = query.split_whitespace().filter(|w| !w.contains(':')).collect::<Vec<_>>().join(" ").replace('"', "");
    let query = if plain.is_empty() { query } else { plain.as_str() };
    let Ok(resp) = http.get("https://en.wikipedia.org/w/api.php").query(&[("action", "query"), ("list", "search"), ("format", "json"), ("srlimit", limit.as_str()), ("srsearch", query)]).header("User-Agent", "StudyHub/1.0 (personal study app)").send().await else { return Vec::new() };
    parse_wikipedia(&resp.text().await.unwrap_or_default())
}

// ---- the services that can search ----

pub fn parse_tinyfish(json: &str) -> Vec<Hit> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else { return Vec::new() };
    v["results"].as_array().into_iter().flatten().filter_map(|r| {
        let url = r["url"].as_str()?.to_string();
        let title = strip_tags(r["title"].as_str().filter(|t| !t.trim().is_empty()).or(r["site_name"].as_str()).unwrap_or(&url));
        Some(Hit { title, url, snippet: strip_tags(r["snippet"].as_str().unwrap_or("")) })
    }).collect()
}

/// Exa gives a title and address; it also gives text, highlights or a summary when those were asked for.
pub fn parse_exa(json: &str) -> Vec<Hit> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else { return Vec::new() };
    v["results"].as_array().into_iter().flatten().filter_map(|r| {
        let url = r["url"].as_str()?.to_string();
        let title = strip_tags(r["title"].as_str().filter(|t| !t.trim().is_empty()).unwrap_or(&url));
        let snippet = r["highlights"].as_array().map(|h| h.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(" ")).filter(|s| !s.is_empty())
            .or_else(|| r["summary"].as_str().map(String::from))
            .or_else(|| r["text"].as_str().map(String::from))
            .unwrap_or_default();
        Some(Hit { title, url, snippet: strip_tags(&snippet).chars().take(400).collect() })
    }).collect()
}

/// What the app has used of each service. Loaded once from the saved settings and saved after every change.
static QUOTA: Mutex<Option<Quota>> = Mutex::new(None);
const QUOTA_KEY: &str = "web_quota";

fn now() -> i64 {
    studyhub_core::util::now()
}

fn with_quota<R>(app: &AppHandle, f: impl FnOnce(&mut Quota) -> R) -> R {
    let mut guard = QUOTA.lock().unwrap_or_else(|e| e.into_inner());
    let loaded = guard.is_some();
    let q = guard.get_or_insert_with(|| app.state::<AppState>().with_hub(|h| h.setting(QUOTA_KEY)).ok().flatten().map(|j| Quota::from_json(&j)).unwrap_or_default());
    let before = if loaded { q.to_json() } else { String::new() };
    let out = f(q);
    let after = q.to_json();
    if after != before {
        let _ = app.state::<AppState>().with_hub(|h| h.set_setting(QUOTA_KEY, &after));
    }
    out
}

/// Every service with its use and state, for the Settings page.
pub fn status(app: &AppHandle) -> Vec<quota::Status> {
    let t = now();
    with_quota(app, |q| Source::ALL.iter().map(|s| q.status(*s, s.key_name().is_some_and(|k| secret(k).ok().flatten().is_some()), t)).collect())
}

async fn failure_of(src: Source, resp: reqwest::Response) -> Failure {
    let status = resp.status().as_u16();
    let retry = resp.headers().get("retry-after").and_then(|v| v.to_str().ok()).and_then(|v| v.trim().parse::<i64>().ok());
    let body = resp.text().await.unwrap_or_default();
    quota::classify(src, status, &body, retry, now())
}

/// One search on one keyed service.
async fn keyed(http: &reqwest::Client, src: Source, key: &str, query: &str, n: usize) -> std::result::Result<Vec<Hit>, Failure> {
    let req = match src {
        Source::TinyFish => http.get("https://api.search.tinyfish.ai").query(&[("query", query)]).header("X-API-Key", key),
        Source::Exa => http.post("https://api.exa.ai/search").header("x-api-key", key).json(&serde_json::json!({ "query": query, "numResults": n, "type": "auto" })),
        _ => return Err(Failure::Down),
    };
    let resp = req.send().await.map_err(|_| Failure::Down)?;
    if !resp.status().is_success() {
        return Err(failure_of(src, resp).await);
    }
    let body = resp.text().await.map_err(|_| Failure::Down)?;
    let hits = match src {
        Source::TinyFish => parse_tinyfish(&body),
        _ => parse_exa(&body),
    };
    Ok(hits.into_iter().take(n).collect())
}

/// Search results, and a note when they came from somewhere other than the first choice.
///
/// Order: TinyFish, Exa (whichever have a key), then DuckDuckGo, then Wikipedia. A service that is used up,
/// refused or busy is skipped until it can be used again, so searching keeps working and picks the best service
/// back up on its own.
async fn search(app: &AppHandle, http: &reqwest::Client, query: &str, n: usize) -> Result<(Vec<Hit>, Option<String>)> {
    let mut skipped: Vec<String> = Vec::new();
    for src in [Source::TinyFish, Source::Exa] {
        let Some(key) = src.key_name().and_then(|k| secret(k).ok().flatten()) else { continue };
        let t = now();
        if !with_quota(app, |q| q.usable(src, t)) {
            skipped.push(src.name().to_string());
            continue;
        }
        with_quota(app, |q| q.record(src, t));
        match keyed(http, src, &key, query, n).await {
            Ok(hits) => {
                with_quota(app, |q| q.ok(src, now()));
                if hits.is_empty() {
                    continue;
                }
                let note = (!skipped.is_empty()).then(|| format!("{} paused for now, used {}", skipped.join(" and "), src.name()));
                return Ok((hits, note));
            }
            Err(f) => {
                with_quota(app, |q| q.fail(src, &f, now()));
                skipped.push(src.name().to_string());
            }
        }
    }
    let why = if skipped.is_empty() { String::new() } else { format!("{} paused for now, ", skipped.join(" and ")) };
    let page = match http.get("https://html.duckduckgo.com/html/").query(&[("q", query)]).header("User-Agent", UA).send().await {
        Ok(r) if r.status().is_success() => r.text().await.unwrap_or_default(),
        _ => String::new(),
    };
    let hits: Vec<Hit> = if is_challenge(&page) { Vec::new() } else { parse_duckduckgo(&page).into_iter().take(n).collect() };
    if !hits.is_empty() {
        return Ok((hits, (!why.is_empty()).then(|| format!("{why}used DuckDuckGo"))));
    }
    // The search site refused an automated search (or was unreachable). Wikipedia answers many study questions.
    let wiki = wikipedia(http, query, n.min(4)).await;
    if !wiki.is_empty() {
        return Ok((wiki, Some(format!("{why}used Wikipedia only"))));
    }
    Err(fail(unavailable(app)))
}

/// The message when no way of searching the web worked, saying when it comes back.
fn unavailable(app: &AppHandle) -> String {
    let t = now();
    let back = with_quota(app, |q| quota::earliest(q, t));
    let has_key = [Source::TinyFish, Source::Exa].iter().any(|s| s.key_name().is_some_and(|k| secret(k).ok().flatten().is_some()));
    match back {
        Some((src, at)) => format!("Web search is unavailable right now ({} comes back {}). Answering from your files and general knowledge.", src.name(), quota::when(at, t)),
        None if has_key => "Web search is unavailable right now. Answering from your files and general knowledge.".into(),
        None => "Web search didn't answer. A free TinyFish or Exa key in Settings makes it dependable. Answering from your files and general knowledge.".into(),
    }
}

/// A page's title and text: from the cache, else fetched plainly, else through a reader service for pages built by scripts.
async fn read_page(app: &AppHandle, http: &reqwest::Client, url: &str) -> Option<(String, String)> {
    let state = app.state::<AppState>();
    if let Some(hit) = state.with_hub(|h| Ok(h.cached_page(url, CACHE_SECONDS))).ok().flatten() {
        return Some(hit);
    }
    let plain = async {
        let r = http.get(url).header("User-Agent", UA).header("Accept", "text/html,text/plain").send().await.ok()?;
        let ctype = r.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_lowercase();
        if !r.status().is_success() || !(ctype.contains("html") || ctype.contains("text/plain")) {
            return None;
        }
        let html: String = r.text().await.ok()?.chars().take(MAX_BODY).collect();
        let (title, text) = page_text(&html);
        (text.chars().count() >= 400).then_some((title, text))
    }
    .await;
    let found = match plain {
        Some(p) => Some(p),
        None => {
            let r = http.get(format!("https://r.jina.ai/{url}")).header("Accept", "text/plain").send().await.ok()?;
            let text = r.text().await.ok().filter(|t| t.chars().count() >= 400)?;
            let title = text.lines().find_map(|l| l.strip_prefix("Title:")).map(|t| t.trim().to_string()).unwrap_or_default();
            Some((title, text.chars().take(MAX_BODY).collect()))
        }
    };
    if let Some((t, b)) = &found {
        let _ = state.with_hub(|h| h.store_page(url, t, b));
    }
    found
}

fn domain(url: &str) -> String {
    url.split("//").nth(1).unwrap_or(url).split('/').next().unwrap_or(url).trim_start_matches("www.").to_string()
}

fn terms(q: &str) -> HashSet<String> {
    super::prompt::content_words(q)
}

/// How well a piece of text matches the question's words.
fn score(text: &str, q: &HashSet<String>) -> usize {
    let t = text.to_lowercase();
    q.iter().filter(|w| t.contains(w.as_str())).count()
}

/// The best passages from some pages for a question, at most three from any one page.
pub fn best_passages(pages: &[(String, String, String)], query: &str) -> Vec<Passage> {
    let q = terms(query);
    let mut all: Vec<(usize, usize, Passage)> = Vec::new();
    for (pi, (url, title, text)) in pages.iter().enumerate() {
        let pieces = chunk::pieces(&[("w:0".to_string(), text.clone())]);
        for (i, p) in pieces.into_iter().enumerate() {
            let s = score(&p.text, &q);
            all.push((s, pi, Passage { id: 0, item_id: url.clone(), item_title: if title.is_empty() { domain(url) } else { title.clone() }, item_kind: "web".into(), anchor: format!("w:{i}"), ord: i as i64, text: p.text, similarity: None, keyword: true }));
        }
    }
    all.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.ord.cmp(&b.2.ord)));
    let mut per_page = vec![0; pages.len()];
    let mut out = Vec::new();
    for (s, pi, p) in all {
        // a passage must share at least two of the question's words (one, if the question has only one)
        if s == 0 || s < q.len().min(2) || per_page[pi] >= 4 || out.len() >= PASSAGES {
            continue;
        }
        per_page[pi] += 1;
        out.push(p);
    }
    out
}

fn client() -> Result<reqwest::Client> {
    reqwest::Client::builder().connect_timeout(Duration::from_secs(8)).timeout(Duration::from_secs(20)).build().map_err(|e| fail(e.to_string()))
}

/// Web search results, and a note when they came from somewhere other than the first choice.
pub(super) async fn find(app: &AppHandle, query: &str, n: usize) -> Result<(Vec<Hit>, Option<String>)> {
    search(app, &client()?, query, n).await
}

/// Only public web addresses are opened: never this computer, a home network, or anything with a login in the address.
pub fn is_public_url(url: &str) -> bool {
    let Ok(u) = reqwest::Url::parse(url) else { return false };
    if !matches!(u.scheme(), "http" | "https") || !u.username().is_empty() || u.password().is_some() {
        return false;
    }
    let Some(host) = u.host_str() else { return false };
    let host = host.trim_matches(|c| c == '[' || c == ']').to_lowercase();
    if host == "localhost" || host.ends_with(".localhost") || host.ends_with(".local") || host.ends_with(".internal") || !host.contains('.') && !host.contains(':') {
        return false;
    }
    match host.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V4(ip)) => !(ip.is_private() || ip.is_loopback() || ip.is_link_local() || ip.is_unspecified() || ip.is_broadcast()),
        Ok(std::net::IpAddr::V6(ip)) => !(ip.is_loopback() || ip.is_unspecified() || (ip.segments()[0] & 0xfe00) == 0xfc00 || (ip.segments()[0] & 0xffc0) == 0xfe80),
        Err(_) => true,
    }
}

/// A page read for the agent: its address, title and the passages of it that best match `focus`.
pub struct Opened {
    pub url: String,
    pub title: String,
    pub passages: Vec<Passage>,
}

/// Read some pages (cached for a day) and keep what matches `focus`. Pages that can't be read are returned as errors.
pub(super) async fn open(app: &AppHandle, urls: &[String], focus: &str, stop: &AtomicBool) -> Vec<std::result::Result<Opened, String>> {
    let Ok(http) = client() else { return urls.iter().map(|_| Err("No network client.".to_string())).collect() };
    let http = &http;
    // The pages are fetched side by side (results keep the order of the addresses).
    let work: Vec<_> = urls.iter().take(PAGES).map(|url| open_one(app, http, url, focus, stop)).collect();
    stream::iter(work).buffered(PAGES).collect().await
}

async fn open_one(app: &AppHandle, http: &reqwest::Client, url: &str, focus: &str, stop: &AtomicBool) -> std::result::Result<Opened, String> {
    if stop.load(Ordering::Relaxed) {
        return Err("Stopped.".to_string());
    }
    if !is_public_url(url) {
        return Err(format!("{url} is not a public web address."));
    }
    match read_page(app, http, url).await {
        Some((title, text)) => {
            let pages = [(url.to_string(), title.clone(), text)];
            let passages = best_passages(&pages, focus);
            Ok(Opened { url: url.to_string(), title: if title.is_empty() { domain(url) } else { title }, passages })
        }
        None => Err(format!("Couldn't read {}.", domain(url))),
    }
}

/// A search result's snippet as a passage, for pages that can't be opened.
pub fn snippet_passage(hit: &Hit, i: usize) -> Passage {
    Passage { id: 0, item_id: hit.url.clone(), item_title: hit.title.clone(), item_kind: "web".into(), anchor: format!("w:s{i}"), ord: i as i64, text: hit.snippet.clone(), similarity: None, keyword: true }
}

pub fn domain_of(url: &str) -> String {
    domain(url)
}

/// The person asked for the web outright.
pub fn asks_for_web(question: &str) -> bool {
    let q = question.to_lowercase();
    ["search the web", "search online", "search the internet", "on the internet", "look it up", "look up online", "google ", "on the web", "web search", "search the net"].iter().any(|k| q.contains(k))
}

/// "auto" (the agent decides), "always" (the question asks for the web) or "off" (the question says not to).
pub fn mode_for(question: &str) -> &'static str {
    let q = question.to_lowercase();
    let no = ["don't search the web", "do not search the web", "dont search the web", "without searching the web", "without the web", "without internet", "without the internet", "no web search", "no internet", "offline", "don't use the web", "do not use the web", "don't look it up online", "from my notes only", "only from my notes", "only use my notes", "only my files"];
    if no.iter().any(|k| q.contains(k)) {
        "off"
    } else if asks_for_web(question) {
        "always"
    } else {
        "auto"
    }
}

/// The answer changes over time, so what is stored may be out of date.
pub fn time_sensitive(question: &str) -> bool {
    let q = question.to_lowercase();
    ["latest", "currently", "right now", "today", "this week", "this month", "this year", "news", "recent ", "recently", "price of", "how much does", "release date", "newest", "up to date", "up-to-date", "2025", "2026"].iter().any(|k| q.contains(k))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DDG: &str = r#"<div class="result"><h2 class="result__title"><a rel="nofollow" class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Fen.wikipedia.org%2Fwiki%2FEntropy&amp;rut=abc">Entropy - <b>Wikipedia</b></a></h2>
      <a class="result__snippet" href="//duckduckgo.com/l/?uddg=x">Entropy is a <b>measure</b> of disorder &amp; uncertainty.</a></div>
      <div class="result"><a class="result__a" href="https://example.com/a?b=1">Second &quot;hit&quot;</a><a class="result__snippet" href="x">Another snippet</a></div>
      <div class="result"><a class="result__a" href="//duckduckgo.com/y.js?ad=1">An ad</a></div>"#;

    #[test]
    fn duckduckgo_results_are_read() {
        let hits = parse_duckduckgo(DDG);
        assert_eq!(hits.len(), 2, "the ad redirect is dropped: {hits:?}");
        assert_eq!(hits[0], Hit { title: "Entropy - Wikipedia".into(), url: "https://en.wikipedia.org/wiki/Entropy".into(), snippet: "Entropy is a measure of disorder & uncertainty.".into() });
        assert_eq!((hits[1].title.as_str(), hits[1].url.as_str()), ("Second \"hit\"", "https://example.com/a?b=1"));
    }

    #[test]
    fn a_human_check_page_is_noticed_and_wikipedia_results_are_read() {
        assert!(is_challenge("<div class=\"anomaly-modal__title\">Unfortunately, bots use DuckDuckGo too.</div>"));
        assert!(!is_challenge(DDG));
        let j = r#"{"query":{"search":[{"title":"Second law of thermodynamics","snippet":"The <span class=\"searchmatch\">second</span> law &amp; entropy","pageid":1},{"title":"Carnot cycle (heat)","snippet":"A cycle"}]}}"#;
        let h = parse_wikipedia(j);
        assert_eq!(h.len(), 2);
        assert_eq!((h[0].url.as_str(), h[0].snippet.as_str()), ("https://en.wikipedia.org/wiki/Second_law_of_thermodynamics", "The second law & entropy"));
        assert_eq!(h[1].url, "https://en.wikipedia.org/wiki/Carnot_cycle_(heat)");
        assert!(parse_wikipedia("{}").is_empty());
    }

    #[test]
    fn tinyfish_and_exa_results_are_read() {
        let t = r#"{"query":"q","results":[{"position":1,"site_name":"Example","title":"A <b>page</b>","snippet":"About &amp; more","url":"https://a.test/x"},{"position":2,"site_name":"Site","title":"","snippet":"","url":"https://b.test"},{"title":"no url"}],"total_results":2,"page":0}"#;
        let h = parse_tinyfish(t);
        assert_eq!(h.len(), 2);
        assert_eq!(h[0], Hit { title: "A page".into(), url: "https://a.test/x".into(), snippet: "About & more".into() });
        assert_eq!(h[1].title, "Site");
        assert!(parse_tinyfish("{}").is_empty() && parse_tinyfish("<html>").is_empty());
        let e = r#"{"results":[{"title":"Exa one","url":"https://c.test","highlights":["first part","second part"]},{"title":"Two","url":"https://d.test","text":"Body text here"},{"title":"Three","url":"https://e.test"},{"title":"x"}]}"#;
        let h = parse_exa(e);
        assert_eq!(h.len(), 3);
        assert_eq!(h[0].snippet, "first part second part");
        assert_eq!(h[1].snippet, "Body text here");
        assert_eq!(h[2].snippet, "");
    }

    #[test]
    fn page_text_keeps_the_article_and_drops_the_furniture() {
        let html = format!("<html><head><title>My &amp; Page</title><script>var x = 'noise noise noise noise noise noise';</script></head><body><nav>Home About Contact us today please</nav>\
            <article><h1>Heading of the long article is here</h1><p>{}</p><p>Short.</p></article><footer>Copyright footer text that is long enough to count</footer></body></html>", "Entropy always increases in an isolated system over time. ".repeat(12));
        let (title, text) = page_text(&html);
        assert_eq!(title, "My & Page");
        assert!(text.contains("Heading of the long article is here"));
        assert!(text.contains("Entropy always increases"));
        assert!(!text.contains("noise") && !text.contains("Copyright") && !text.contains("Home About"));
        assert!(!text.lines().any(|l| l == "Short."), "tiny lines are dropped");
    }

    #[test]
    fn entities_and_percent_codes_decode() {
        assert_eq!(decode_entities("a &amp; b &#39;c&#39; &lt;d&gt; &#x41; &unknown; &"), "a & b 'c' <d> A &unknown; &");
        assert_eq!(percent_decode("https%3A%2F%2Fa.test%2Fx%20y"), "https://a.test/x y");
    }

    #[test]
    fn the_best_passages_match_the_question_and_cap_each_page() {
        let long = |w: &str| format!("{} ", format!("{w} is discussed here at length with many details that go on. ").repeat(30));
        let pages = vec![("https://a.test/x".to_string(), "A".to_string(), long("entropy")), ("https://b.test/y".to_string(), String::new(), long("weather"))];
        let ps = best_passages(&pages, "what is entropy");
        assert!(!ps.is_empty() && ps.len() <= 4);
        assert!(ps.iter().all(|p| p.item_kind == "web" && p.item_id == "https://a.test/x"), "unrelated page isn't quoted");
    }

    #[test]
    fn only_public_addresses_are_opened() {
        for ok in ["https://en.wikipedia.org/wiki/Entropy", "http://example.com/a?b=1", "https://8.8.8.8/x"] {
            assert!(is_public_url(ok), "{ok}");
        }
        for bad in ["http://localhost:8080/", "http://127.0.0.1/", "http://192.168.1.5/admin", "http://10.0.0.2/", "http://169.254.169.254/latest/meta-data", "http://[::1]/", "file:///etc/passwd", "ftp://example.com/", "https://user:pw@example.com/", "http://intranet/", "http://printer.local/", "not a url"] {
            assert!(!is_public_url(bad), "{bad}");
        }
    }

    #[test]
    fn some_questions_call_for_the_web() {
        assert!(time_sensitive("What is the latest version of Rust?"));
        assert!(asks_for_web("search the web for heat engines"));
        assert_eq!(mode_for("search the web for heat engines"), "always");
        assert_eq!(mode_for("Explain entropy"), "auto");
        assert_eq!(mode_for("Don't search the web, use my notes"), "off");
        assert_eq!(mode_for("explain this offline please"), "off");
        assert!(!asks_for_web("what is the latest version") && !time_sensitive("Explain the second law in this lecture"));
    }
}
