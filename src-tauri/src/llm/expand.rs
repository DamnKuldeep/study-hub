//! Searching with more than the student's own words. A question is seldom phrased the way the source phrases the
//! answer, so the model first writes a few other wordings and a short sample answer in the source's vocabulary. All
//! of them are searched and the rankings merged. If the model can't be reached, the plain question is searched.

use super::agent::Inputs;
use super::ask::ask_json;
use serde_json::Value;
use studyhub_core::knowledge::Query;

const SYSTEM: &str = "You help search a student's study material. You are given a question and the titles of the files that will be searched. Reply with one JSON object and nothing else:
{\"wordings\":[\"...\"],\"answer\":\"...\"}
\"wordings\": up to 3 other ways to search for the same thing. Each is a short run of words the SOURCE itself would use: the technical term, the name, the symbol, a synonym, the way a textbook or a lecturer would put it. Not a sentence addressed to a person, and not a repeat of the question.
\"answer\": a plausible 2 to 3 sentence answer, written as the source would state it, using the terms and phrases such a source would use. It is only used to find matching text, so it may be incomplete or wrong in detail, but it must stay on the topic asked.
If the question refers to the conversation (\"it\", \"that\", \"the second one\"), use the conversation to work out what it means, and write wordings and answer about that.";

#[derive(Debug, Default, PartialEq)]
pub struct Expansion {
    pub wordings: Vec<String>,
    pub sample: String,
}

fn clip(s: &str, n: usize) -> String {
    s.chars().take(n).collect::<String>().trim().to_string()
}

/// Read the model's reply; anything unusable is dropped. `asked` is not repeated as a wording.
pub fn parse(v: &Value, asked: &str) -> Expansion {
    let mut wordings: Vec<String> = Vec::new();
    if let Some(list) = v.get("wordings").and_then(Value::as_array) {
        for w in list.iter().filter_map(Value::as_str) {
            let w = clip(w, 200);
            let key = w.to_lowercase();
            let alnum = w.chars().filter(|c| c.is_alphanumeric()).count();
            if alnum >= 3 && key != asked.trim().to_lowercase() && !wordings.iter().any(|x| x.to_lowercase() == key) {
                wordings.push(w);
            }
            if wordings.len() == 3 {
                break;
            }
        }
    }
    let sample = v.get("answer").and_then(Value::as_str).map(|a| clip(a, 700)).unwrap_or_default();
    Expansion { wordings, sample }
}

/// The searches to run: the question as asked counts most, then the other wordings, then the sample answer.
pub fn queries(asked: &str, e: &Expansion) -> Vec<Query> {
    let mut qs = vec![Query::words(asked, 1.0)];
    qs.extend(e.wordings.iter().map(|w| Query::words(w.clone(), 0.8)));
    if !e.sample.is_empty() {
        qs.push(Query::words(e.sample.clone(), 0.7));
    }
    qs
}

/// Ask the model for other wordings and a sample answer. None when it can't be done: the caller then searches as before.
pub async fn expand(inp: &Inputs<'_>, asked: &str) -> Option<Expansion> {
    let titles: Vec<String> = inp.files.list.iter().take(8).map(|(_, it, _)| format!("“{}”", it.title)).collect();
    let mut user = format!("Files searched: {}\n", titles.join(", "));
    if !inp.recent.is_empty() {
        user.push_str(&format!("Conversation so far:\n{}\n", inp.recent));
    }
    user.push_str(&format!("Student's question: {}\nSearch for: {asked}", inp.question));
    let v = ask_json(inp.app, inp.ep, SYSTEM, user, 700, inp.stop).await.ok()?;
    let e = parse(&v, asked);
    (!e.wordings.is_empty() || !e.sample.is_empty()).then_some(e)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn wordings_are_cleaned_and_capped() {
        let v = json!({"wordings":["Backpropagation","backpropagation","how do nets learn","  ","x","chain rule","weight update","loss gradient"],"answer":"Training adjusts weights."});
        let e = parse(&v, "How do nets learn");
        assert_eq!(e.wordings, vec!["Backpropagation", "chain rule", "weight update"]);
        assert_eq!(e.sample, "Training adjusts weights.");
    }

    #[test]
    fn a_reply_of_the_wrong_shape_gives_nothing() {
        assert_eq!(parse(&json!({"wordings":"no","answer":5}), "q"), Expansion::default());
        assert_eq!(parse(&json!([1, 2]), "q"), Expansion::default());
    }

    #[test]
    fn the_question_counts_most() {
        let e = Expansion { wordings: vec!["a b c".into()], sample: "some answer".into() };
        let qs = queries("asked words", &e);
        assert_eq!(qs.len(), 3);
        assert!(qs[0].weight > qs[1].weight && qs[1].weight > qs[2].weight);
        assert_eq!(qs[0].text, "asked words");
        assert_eq!(queries("only", &Expansion::default()).len(), 1);
    }
}
