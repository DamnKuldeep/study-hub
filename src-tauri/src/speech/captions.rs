//! Captions: what YouTube already has (typed by the uploader, or generated automatically).

use studyhub_core::library::transcripts::Segment;

/// Read YouTube's "json3" caption format into timed lines.
pub fn parse_json3(text: &str) -> Vec<Segment> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else { return Vec::new() };
    let mut out: Vec<Segment> = Vec::new();
    for ev in v["events"].as_array().into_iter().flatten() {
        let Some(segs) = ev["segs"].as_array() else { continue };
        let line: String = segs.iter().filter_map(|s| s["utf8"].as_str()).collect::<String>().replace('\n', " ");
        let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if line.is_empty() {
            continue;
        }
        let start = ev["tStartMs"].as_f64().unwrap_or(0.0) / 1000.0;
        if out.last().is_some_and(|p| p.text == line) {
            continue; // automatic captions often repeat a line as they roll
        }
        out.push(Segment { start, text: line });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json3_becomes_timed_lines_without_blanks_or_repeats() {
        let j = r#"{"events":[
            {"tStartMs":0,"dDurationMs":2000,"segs":[{"utf8":"Hello"},{"utf8":" there","tOffsetMs":400}]},
            {"tStartMs":1500,"aAppend":1,"segs":[{"utf8":"\n"}]},
            {"tStartMs":2000,"dDurationMs":1000},
            {"tStartMs":2500,"segs":[{"utf8":"Hello there"}]},
            {"tStartMs":4250,"segs":[{"utf8":"  Second\nline "}]}
        ]}"#;
        let s = parse_json3(j);
        assert_eq!(s, vec![Segment { start: 0.0, text: "Hello there".into() }, Segment { start: 4.25, text: "Second line".into() }]);
        assert!(parse_json3("not json").is_empty());
        assert!(parse_json3("{}").is_empty());
    }
}
