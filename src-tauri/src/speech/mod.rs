//! Turning what is said in a video or recording into text, kept once per item.
//!
//! Captions are tried first (quick, free); if there are none the audio is fetched, listened to by a
//! speech model on this computer, and then deleted along with every temporary file.

pub mod captions;
pub mod job;
pub mod proc;
pub mod tools;
pub mod whisper;

use std::path::PathBuf;
use tokio::sync::Mutex;

/// Shared state: where the helper programs live and a lock so only one transcription runs at a time.
pub struct Speech {
    pub tools: tools::Tools,
    pub busy: Mutex<()>,
    pub tmp: PathBuf,
}

impl Speech {
    pub fn new(ai_root: PathBuf) -> Self {
        let tmp = ai_root.join("tmp");
        sweep(&tmp);
        Self { tools: tools::Tools::new(ai_root.join("tools")), busy: Mutex::new(()), tmp }
    }
}

/// Remove anything an interrupted job left behind (audio, converted sound, caches).
pub fn sweep(tmp: &std::path::Path) {
    if tmp.exists() {
        std::fs::remove_dir_all(tmp).ok();
    }
}

/// A scratch folder that is deleted when dropped, however the job ends.
pub struct Scratch(pub PathBuf);

impl Scratch {
    pub fn new(root: &std::path::Path) -> std::io::Result<Self> {
        let dir = root.join(format!("job-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)));
        std::fs::create_dir_all(&dir)?;
        Ok(Self(dir))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}
