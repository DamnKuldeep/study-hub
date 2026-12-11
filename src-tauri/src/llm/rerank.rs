//! Choosing among candidates. The merged search returns more passages than the answer can use; the model reads a short
//! piece of each and says which actually help with the question. If it can't, the merged order stands.

use super::agent::Inputs;
use super::ask::ask_json;
use serde_json::Value;
use studyhub_core::knowledge::Passage;

const SYSTEM: &str = "You choose which passages of a student's study material help answer a question. You are given the question and numbered passages (each cut short). Reply with one JSON object and nothing else:
{\"best\":[3,1,7]}
List the numbers of the passages that directly help answer the question (they state the answer, define the thing asked about, show the steps, or give the example or evidence needed), most useful first. Leave out passages that only mention the topic, repeat another, or are about something else. At most the number you are told. An empty list is allowed when none help.";

/// How much of each passage the model reads.
const SNIPPET: usize = 320;
/// However the model answers, at least this many passages are kept (the rest of the merged order fills in).
const KEEP_AT_LEAST: usize = 3;

/// The numbers in `best` as 0-based positions: valid, without repeats.
pub fn parse_picks(v: &Value, n: usize) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    if let Some(list) = v.get("best").and_then(Value::as_array) {
        for x in list {
            let num = x.as_u64().or_else(|| x.as_str().and_then(|s| s.trim().trim_start_matches(['P', 'p', '[']).trim_end_matches(']').parse().ok()));
            if let Some(i) = num.and_then(|k| (k as usize).checked_sub(1)).filter(|i| *i < n) {
                if !out.contains(&i) {
                    out.push(i);
                }
            }
        }
    }
    out
}

/// The final order of positions: the model's picks first, then the merged order fills up to `KEEP_AT_LEAST` (or all of
/// `k`, when the model picked nothing usable).
pub fn order(n: usize, picks: &[usize], k: usize) -> Vec<usize> {
    let mut out: Vec<usize> = picks.iter().copied().filter(|i| *i < n).take(k).collect();
    let floor = if picks.is_empty() { k } else { KEEP_AT_LEAST.min(k) };
    for i in 0..n {
        if out.len() >= floor {
            break;
        }
        if !out.contains(&i) {
            out.push(i);
        }
    }
    out
}

/// `candidates` in the merged order; returns up to `k` of them, the most useful first.
pub async fn rerank(inp: &Inputs<'_>, asked: &str, candidates: Vec<Passage>, k: usize) -> Vec<Passage> {
    let n = candidates.len();
    if n <= 1 {
        return candidates;
    }
    let mut user = String::new();
    if !inp.recent.is_empty() {
        user.push_str(&format!("Conversation so far:\n{}\n\n", inp.recent));
    }
    user.push_str(&format!("Student's question: {}\nSearched for: {asked}\nChoose at most {k}.\n\nPassages:\n", inp.question));
    for (i, p) in candidates.iter().enumerate() {
        let t: String = p.text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(SNIPPET).collect();
        user.push_str(&format!("[{}] ({}) {t}\n", i + 1, p.item_title));
    }
    let picks = match ask_json(inp.app, inp.ep, SYSTEM, user, 400, inp.stop).await {
        Ok(v) => parse_picks(&v, n),
        Err(_) => Vec::new(),
    };
    let mut slots: Vec<Option<Passage>> = candidates.into_iter().map(Some).collect();
    order(n, &picks, k).into_iter().filter_map(|i| slots[i].take()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn picks_are_read_leniently_and_checked() {
        assert_eq!(parse_picks(&json!({"best":[3, "1", "P2", 3, 0, 99, "x"]}), 5), vec![2, 0, 1]);
        assert!(parse_picks(&json!({"best":"3"}), 5).is_empty());
        assert!(parse_picks(&json!({}), 5).is_empty());
    }

    #[test]
    fn the_model_decides_the_order_but_never_leaves_too_few() {
        assert_eq!(order(10, &[4, 1], 8), vec![4, 1, 0]);
        assert_eq!(order(10, &[4, 1, 7, 2], 3), vec![4, 1, 7]);
        // nothing usable from the model: the merged order stands
        assert_eq!(order(5, &[], 3), vec![0, 1, 2]);
        // fewer candidates than the floor
        assert_eq!(order(2, &[1], 8), vec![1, 0]);
    }
}
