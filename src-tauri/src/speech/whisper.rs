//! Listening to a recording with whisper.cpp, entirely on this computer.

use super::proc;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use studyhub_core::library::transcripts::Segment;
use studyhub_core::{Error, Result};
use tokio::process::Command;

/// Segments from whisper's JSON output. Sound descriptions like "[MUSIC]" are not speech and are dropped.
pub fn parse(json: &str) -> Vec<Segment> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else { return Vec::new() };
    v["transcription"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| {
            let text = s["text"].as_str()?.split_whitespace().collect::<Vec<_>>().join(" ");
            let sound = (text.starts_with('[') && text.ends_with(']')) || (text.starts_with('(') && text.ends_with(')'));
            (!text.is_empty() && !sound).then(|| Segment { start: s["offsets"]["from"].as_f64().unwrap_or(0.0) / 1000.0, text })
        })
        .collect()
}

/// "whisper_print_progress_callback: progress =  45%" → 45
pub fn progress_of(line: &str) -> Option<u32> {
    let rest = line.split("progress =").nth(1)?;
    rest.trim().trim_end_matches('%').trim().parse().ok()
}

fn threads() -> usize {
    (std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4) / 2).clamp(2, 8)
}

/// Listen to a 16 kHz mono wav file. `progress` gets 0–100.
pub async fn listen(binary: &Path, model: &Path, wav: &Path, work: &Path, cancel: &AtomicBool, mut progress: impl FnMut(u32)) -> Result<Vec<Segment>> {
    let prefix = work.join("speech");
    let mut cmd = Command::new(binary);
    cmd.arg("-m").arg(model).arg("-f").arg(wav).arg("-oj").arg("-of").arg(&prefix).args(["-l", "en", "-pp", "-t"]).arg(threads().to_string());
    if let Some(dir) = binary.parent() {
        cmd.current_dir(dir);
    }
    proc::run(cmd, cancel, |l| {
        if let Some(p) = progress_of(l) {
            progress(p.min(100));
        }
    })
    .await?;
    let json = std::fs::read_to_string(prefix.with_extension("json")).map_err(|_| Error::Invalid("The speech engine finished but wrote nothing.".into()))?;
    Ok(parse(&json))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_is_read_and_non_speech_is_dropped() {
        let j = r#"{"transcription":[
            {"offsets":{"from":0,"to":2000},"text":" [BLANK_AUDIO]"},
            {"offsets":{"from":2500,"to":5000},"text":"  Today we  start. "},
            {"offsets":{"from":5000,"to":6000},"text":" (music)"},
            {"offsets":{"from":61500,"to":63000},"text":" Done."}
        ]}"#;
        let s = parse(j);
        assert_eq!(s.len(), 2);
        assert_eq!((s[0].start, s[0].text.as_str()), (2.5, "Today we start."));
        assert_eq!(s[1].start, 61.5);
        assert!(parse("oops").is_empty());
    }

    #[test]
    fn progress_lines_are_understood() {
        assert_eq!(progress_of("whisper_print_progress_callback: progress =  45%"), Some(45));
        assert_eq!(progress_of("whisper_print_progress_callback: progress = 100%"), Some(100));
        assert_eq!(progress_of("system_info: n_threads = 4"), None);
    }
}
