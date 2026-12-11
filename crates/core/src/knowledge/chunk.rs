//! Cutting text into passages small enough to embed and to quote.

/// Longest passage, in characters. Kept well under the embedding model's 512-token limit, even for code.
pub const MAX_CHARS: usize = 1000;
/// How much of the end of one passage is repeated at the start of the next, so a sentence on the boundary isn't lost.
const OVERLAP: usize = 120;
/// Passages shorter than this are joined to the one after them.
const MIN_CHARS: usize = 80;

#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub anchor: String,
    pub text: String,
}

fn squash(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Where to cut near `limit`: after a sentence end if one is close, else at a space.
fn cut_point(chars: &[char], limit: usize) -> usize {
    if chars.len() <= limit {
        return chars.len();
    }
    let floor = limit * 2 / 3;
    for i in (floor..limit).rev() {
        if matches!(chars[i], '.' | '!' | '?' | ';') && chars.get(i + 1).is_some_and(|c| c.is_whitespace()) {
            return i + 1;
        }
    }
    (floor..limit).rev().find(|&i| chars[i].is_whitespace()).unwrap_or(limit)
}

/// Split one block of text into overlapping passages.
fn split(text: &str) -> Vec<String> {
    let chars: Vec<char> = squash(text).chars().collect();
    let mut out = Vec::new();
    let mut start = 0;
    while start < chars.len() {
        let end = start + cut_point(&chars[start..], MAX_CHARS);
        out.push(chars[start..end].iter().collect::<String>().trim().to_string());
        if end >= chars.len() {
            break;
        }
        start = end.saturating_sub(OVERLAP).max(start + 1);
    }
    out.retain(|s| !s.is_empty());
    out
}

/// Turn positioned blocks (a page, a block of lines, a stretch of transcript) into passages.
/// A passage starts where its anchor says; only tiny passages ever run on into the next position.
pub fn pieces(blocks: &[(String, String)]) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::new();
    for (anchor, text) in blocks {
        for part in split(text) {
            out.push(Piece { anchor: anchor.clone(), text: part });
        }
    }
    // Very short passages (a heading alone on a page) carry little meaning on their own.
    let mut merged: Vec<Piece> = Vec::new();
    for p in out {
        match merged.last_mut() {
            Some(prev) if prev.text.chars().count() < MIN_CHARS && prev.text.chars().count() + p.text.chars().count() < MAX_CHARS => {
                prev.text.push(' ');
                prev.text.push_str(&p.text);
            }
            _ => merged.push(p),
        }
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_text_is_one_passage_with_its_anchor() {
        let p = pieces(&[("p:3".into(), "Entropy never   decreases\nin a closed system.".into())]);
        assert_eq!(p, vec![Piece { anchor: "p:3".into(), text: "Entropy never decreases in a closed system.".into() }]);
    }

    #[test]
    fn long_text_is_cut_at_sentences_with_overlap_and_nothing_is_lost() {
        let sentence = "The second law of thermodynamics limits what engines can do. ";
        let text = sentence.repeat(60);
        let p = pieces(&[("p:1".into(), text.clone())]);
        assert!(p.len() > 3);
        assert!(p.iter().all(|x| x.text.chars().count() <= MAX_CHARS && x.anchor == "p:1"));
        assert!(p.iter().all(|x| x.text.ends_with('.')), "cuts land on sentence ends");
        let joined = p.iter().map(|x| x.text.as_str()).collect::<Vec<_>>().join(" ");
        assert!(joined.matches("second law").count() >= 60);
    }

    #[test]
    fn text_without_spaces_or_full_stops_still_gets_cut() {
        let p = pieces(&[("l:1".into(), "x".repeat(2500))]);
        assert!(p.len() >= 3);
        assert!(p.iter().all(|x| x.text.chars().count() <= MAX_CHARS));
    }

    #[test]
    fn tiny_neighbours_are_joined_and_blank_blocks_vanish() {
        let p = pieces(&[("p:1".into(), "Chapter 1".into()), ("p:2".into(), "   ".into()), ("p:3".into(), "Body text of the chapter goes here.".into())]);
        assert_eq!(p.len(), 1);
        assert!(p[0].text.starts_with("Chapter 1 Body"));
    }
}
