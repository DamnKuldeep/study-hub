//! Reading JSON out of what a model wrote.

use serde_json::Value;

/// The first JSON object in some text (models like to wrap it in a code fence or add a sentence).
pub fn extract_json(text: &str) -> Option<Value> {
    let start = text.find('{')?;
    let end = text.rfind('}')?;
    serde_json::from_str(text.get(start..=end)?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_is_found_inside_chatter_and_fences() {
        let v = extract_json("Sure! ```json\n{\"action\": \"search\", \"query\": \"entropy\"}\n``` hope that helps").unwrap();
        assert_eq!(v["action"], "search");
        assert!(extract_json("no json here").is_none());
        assert!(extract_json("{broken").is_none());
    }
}
