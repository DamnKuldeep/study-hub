//! The pictures in an answer (charts, diagrams, quizzes, networks, sketches) are checked in the window before the
//! student sees them. A block that would fail to draw is sent back to the model with the exact error and the exact
//! code, up to twice, and the repaired block replaces it. Only a block that still fails is left for the student to see.

use super::client::Message;
use super::prompt;
use crate::commands::ai::Ai;
use serde::{Deserialize, Serialize};
use std::sync::atomic::AtomicBool;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

/// The kinds of block the window can draw.
pub const KINDS: &[&str] = &["chart", "mermaid", "quiz", "network", "sketch"];
/// Repairs tried for one block.
const MAX_REPAIRS: usize = 2;
/// Longest the window may take to check one block, as seen from here.
const WAIT: Duration = Duration::from_secs(12);

#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub kind: String,
    /// Where the opening fence starts and the closing fence ends, in bytes.
    pub start: usize,
    pub end: usize,
    pub code: String,
}

/// Every closed block of a drawable kind, in order. Other code blocks are skipped over, so a fence inside one is not mistaken for a block.
pub fn find_blocks(text: &str) -> Vec<Block> {
    find_all_blocks(text).into_iter().filter(|b| KINDS.contains(&b.kind.as_str())).collect()
}

/// Every closed code block, of any kind.
fn find_all_blocks(text: &str) -> Vec<Block> {
    let mut out = Vec::new();
    let mut pos = 0;
    let mut open: Option<(String, usize, usize)> = None;
    for line in text.split_inclusive('\n') {
        if let Some(info) = line.trim_start().strip_prefix("```") {
            match open.take() {
                None => open = Some((info.trim().to_lowercase(), pos, pos + line.len())),
                Some((kind, start, code_start)) => {
                    out.push(Block { kind, start, end: pos + line.len(), code: text[code_start..pos].trim_end().to_string() });
                }
            }
        }
        pos += line.len();
    }
    out
}

/// The text with one block's code replaced.
pub fn replace_block(text: &str, b: &Block, code: &str) -> String {
    let newline = if text[..b.end].ends_with('\n') { "\n" } else { "" };
    format!("{}```{}\n{}\n```{}{}", &text[..b.start], b.kind, code.trim_end(), newline, &text[b.end..])
}

/// The corrected code in a model's reply: the first block of the right kind, or the whole reply when it has no fences.
pub fn corrected_code(reply: &str, kind: &str) -> Option<String> {
    if let Some(b) = find_blocks(reply).into_iter().find(|b| b.kind == kind) {
        return Some(b.code).filter(|c| !c.trim().is_empty());
    }
    let t = reply.trim();
    (!t.is_empty() && !t.contains("```")).then(|| t.to_string())
}

const CHART_TYPES: &[&str] = &["line", "bar", "scatter", "area", "pie", "descent"];
const MERMAID_STARTS: &[&str] = &["graph ", "flowchart", "sequencediagram", "classdiagram", "statediagram", "erdiagram", "mindmap", "timeline", "gantt", "journey", "gitgraph", "xychart", "quadrantchart", "sankey", "block-beta"];

/// Which picture a block's content is, judged from the content alone, for blocks the model labelled wrongly (or not at all).
fn guess_kind(code: &str) -> Option<&'static str> {
    let t = code.trim();
    let low = t.to_lowercase();
    if t.contains("animate(") && ["circle(", "rect(", "line(", "text(", "arrow(", "box(", "clear("].iter().any(|k| t.contains(k)) {
        return Some("sketch");
    }
    if MERMAID_STARTS.iter().any(|k| low.starts_with(k)) {
        return Some("mermaid");
    }
    if let Ok(serde_json::Value::Object(o)) = serde_json::from_str::<serde_json::Value>(t) {
        if o.get("questions").is_some_and(|q| q.is_array()) {
            return Some("quiz");
        }
        if o.get("layers").is_some_and(|l| l.is_array()) && o.get("series").is_none() {
            return Some("network");
        }
        if o.get("type").and_then(|v| v.as_str()).is_some_and(|ty| CHART_TYPES.contains(&ty)) {
            return Some("chart");
        }
    }
    None
}

fn looks_like_code(line: &str) -> bool {
    let t = line.trim();
    if t.is_empty() {
        return false;
    }
    const STARTS: &[&str] = &["const ", "let ", "var ", "function ", "animate(", "//", "}", "for ", "for(", "if ", "if(", "while", "return", "clear(", "circle(", "line(", "rect(", "text(", "arrow(", "box(", "ctx."];
    STARTS.iter().any(|s| t.starts_with(s)) || t.ends_with([';', '{', '}', ',']) || line.starts_with("  ")
}

fn depth_change(line: &str) -> i32 {
    line.chars().map(|c| match c { '(' | '{' | '[' => 1, ')' | '}' | ']' => -1, _ => 0 }).sum()
}

/// Animation code written straight into the answer without its fence is put inside one, so it is drawn and checked.
fn fence_bare_sketch(text: &str) -> String {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let mut in_fence = false;
    let mut at = None;
    for (i, l) in lines.iter().enumerate() {
        if l.trim_start().starts_with("```") {
            in_fence = !in_fence;
        } else if !in_fence && at.is_none() && l.trim_start().starts_with("animate(") {
            at = Some(i);
        }
    }
    let Some(at) = at else { return text.to_string() };
    // up to the start of the code that leads into it (data and helper functions)
    let mut start = at;
    while start > 0 {
        let prev = lines[start - 1];
        let before_blank = prev.trim().is_empty() && start >= 2 && looks_like_code(lines[start - 2]);
        if looks_like_code(prev) || before_blank {
            start -= 1;
        } else {
            break;
        }
    }
    // down to the line where the animate call closes
    let (mut depth, mut end) = (0, None);
    for (i, l) in lines.iter().enumerate().skip(at) {
        depth += depth_change(l);
        if depth <= 0 {
            end = Some(i);
            break;
        }
    }
    let Some(end) = end else { return text.to_string() };
    let code: String = lines[start..=end].concat();
    let before: String = lines[..start].concat();
    let after: String = lines[end + 1..].concat();
    format!("{before}```sketch\n{}\n```\n{after}", code.trim_end())
}

/// Put every picture where the window expects it: code the model forgot to fence is fenced, and a block labelled
/// wrongly (json, javascript, or nothing) gets the label its content calls for.
pub fn normalize(text: &str) -> String {
    let mut text = fence_bare_sketch(text);
    for b in find_all_blocks(&text).into_iter().rev() {
        if KINDS.contains(&b.kind.as_str()) {
            continue;
        }
        if let Some(kind) = guess_kind(&b.code) {
            text = replace_block(&text, &Block { kind: kind.to_string(), ..b.clone() }, &b.code);
        }
    }
    text
}

#[derive(Clone, Serialize)]
struct Job<'a> {
    id: String,
    kind: &'a str,
    code: &'a str,
}

#[derive(Debug, Deserialize, PartialEq)]
pub struct Verdict {
    pub ok: bool,
    #[serde(default)]
    pub error: Option<String>,
}

pub fn parse_verdict(data: &str) -> Verdict {
    serde_json::from_str(data).unwrap_or(Verdict { ok: true, error: None })
}

/// Ask the window whether a block can be drawn. `None` means it can, or that the window did not answer in time:
/// an unanswered check never holds an answer back.
pub async fn check(app: &AppHandle, kind: &str, code: &str) -> Option<String> {
    let id = format!("check-{}", studyhub_core::util::new_id());
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.state::<Ai>().renders.lock().unwrap().insert(id.clone(), tx);
    let _ = app.emit("check-visual", Job { id: id.clone(), kind, code });
    match tokio::time::timeout(WAIT, rx).await {
        Ok(Ok(data)) => {
            let v = parse_verdict(&data);
            if v.ok { None } else { Some(v.error.unwrap_or_else(|| "It could not be drawn.".into())) }
        }
        _ => {
            app.state::<Ai>().renders.lock().unwrap().remove(&id);
            None
        }
    }
}

fn repair_request(kind: &str, error: &str, code: &str) -> Vec<Message> {
    let system = format!("{}\n\nYou are now repairing one picture block that failed to draw. Reply with ONLY the complete corrected block in a ```{kind} fence and nothing else.", prompt::TUTOR);
    let user = format!("This {kind} block failed to draw.\n\nError: {error}\n\nThe exact block:\n```{kind}\n{code}\n```\n\nFind the real cause in the code (the line named in the error, if there is one), fix it, and keep what the block shows. Check the whole block again for the same kind of mistake before you answer.");
    vec![Message::new("system", system), Message::new("user", user)]
}

/// Check every picture in the answer and repair the ones that fail. Returns the answer, and how many blocks were
/// repaired and how many are still broken.
pub async fn check_and_repair(app: &AppHandle, ep: &super::client::Endpoint, text: &str, stop: &AtomicBool) -> (String, usize, usize) {
    let mut text = text.to_string();
    let (mut repaired, mut broken) = (0, 0);
    // Last block first, so the positions of the earlier ones stay valid after a replacement.
    for block in find_blocks(&text).into_iter().rev() {
        let Some(mut error) = check(app, &block.kind, &block.code).await else { continue };
        let mut code = block.code.clone();
        let mut fixed = false;
        for _ in 0..MAX_REPAIRS {
            if stop.load(std::sync::atomic::Ordering::Relaxed) {
                break;
            }
            let Ok(reply) = super::ask::quick(app, ep, repair_request(&block.kind, &error, &code), 3_000, stop).await else { break };
            let Some(candidate) = corrected_code(&reply, &block.kind) else { break };
            code = candidate;
            match check(app, &block.kind, &code).await {
                None => { fixed = true; break }
                Some(e) => error = e,
            }
        }
        if fixed {
            text = replace_block(&text, &block, &code);
            repaired += 1;
        } else {
            broken += 1;
        }
    }
    (text, repaired, broken)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_are_found_with_their_code_and_position() {
        let t = "Intro\n```sketch\nanimate(() => {})\n```\nMiddle\n```python\nprint(1)\n```\n```mermaid\ngraph LR\n A-->B\n```\nEnd";
        let b = find_blocks(t);
        assert_eq!(b.iter().map(|b| b.kind.as_str()).collect::<Vec<_>>(), ["sketch", "mermaid"]);
        assert_eq!(b[0].code, "animate(() => {})");
        assert_eq!(&t[b[1].start..b[1].end], "```mermaid\ngraph LR\n A-->B\n```\n");
    }

    #[test]
    fn animation_code_without_a_fence_is_fenced_and_the_prose_around_it_is_kept() {
        let t = "Here is the animation.\n\nconst n = 3;\nanimate((t, dt) => {\n  clear();\n  circle(W / 2, H / 2, 10, {fill: palette.blue});\n});\nWhat to watch: the dot.";
        let r = normalize(t);
        assert_eq!(r, "Here is the animation.\n\n```sketch\nconst n = 3;\nanimate((t, dt) => {\n  clear();\n  circle(W / 2, H / 2, 10, {fill: palette.blue});\n});\n```\nWhat to watch: the dot.");
        assert_eq!(normalize(&r), r, "already fenced text is left alone");
        assert_eq!(find_blocks(&r).len(), 1);
    }

    #[test]
    fn a_block_labelled_wrongly_gets_the_label_its_content_calls_for() {
        let t = "```json\n{\"layers\":[2,3,1]}\n```\n```\ngraph LR\n A-->B\n```\n```js\nanimate((t)=>{ circle(1,1,2) })\n```\n```json\n{\"a\":1}\n```\n```python\nprint(1)\n```";
        let kinds: Vec<_> = find_blocks(&normalize(t)).into_iter().map(|b| b.kind).collect();
        assert_eq!(kinds, ["network", "mermaid", "sketch"]);
        assert!(normalize(t).contains("```json\n{\"a\":1}"), "other json stays json");
    }

    #[test]
    fn prose_is_never_taken_for_animation_code() {
        let t = "You can call animate(fn) to move things. It is simple.\nThen draw.";
        assert_eq!(normalize(t), t);
    }

    #[test]
    fn a_fence_inside_another_kind_of_block_is_not_a_picture() {
        let t = "```text\n```chart\n```\nafter";
        // the first ``` opens "text", the second closes it, the third opens an unfinished block
        assert!(find_blocks(t).is_empty());
    }

    #[test]
    fn replacing_a_block_keeps_everything_around_it() {
        let t = "A\n```quiz\n{bad}\n```\nB\n```chart\n{}\n```\nC";
        let b = find_blocks(t);
        let r = replace_block(t, &b[0], "{\"questions\":[]}");
        assert_eq!(r, "A\n```quiz\n{\"questions\":[]}\n```\nB\n```chart\n{}\n```\nC");
        assert_eq!(find_blocks(&r).len(), 2);
    }

    #[test]
    fn the_corrected_code_is_taken_from_a_fence_or_the_bare_reply() {
        assert_eq!(corrected_code("Here:\n```sketch\nlet a = 1\n```\nDone", "sketch").as_deref(), Some("let a = 1"));
        assert_eq!(corrected_code("let a = 1", "sketch").as_deref(), Some("let a = 1"));
        assert_eq!(corrected_code("```chart\n{}\n```", "sketch"), None);
        assert_eq!(corrected_code("   ", "sketch"), None);
    }

    #[test]
    fn an_unreadable_verdict_never_blocks_an_answer() {
        assert_eq!(parse_verdict(r#"{"ok":false,"error":"x is not defined (line 3)"}"#), Verdict { ok: false, error: Some("x is not defined (line 3)".into()) });
        assert!(parse_verdict("garbage").ok);
    }
}
