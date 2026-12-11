//! The helper programs and models transcription needs: where they live, what is installed, and getting them.
//! Anything already on the computer's PATH is used as it is (nothing is downloaded for it).

use crate::download;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Duration;
use studyhub_core::{Error, Result};

const EXE: &str = if cfg!(windows) { ".exe" } else { "" };
const WHISPER_TAG: &str = "v1.9.2";

pub struct Model {
    pub id: &'static str,
    pub name: &'static str,
    pub file: &'static str,
    pub size: u64,
    pub note: &'static str,
}

pub const WHISPER_MODELS: &[Model] = &[
    Model { id: "base.en", name: "Whisper base (English)", file: "ggml-base.en.bin", size: 147_964_211, note: "Fast and good for clear speech. Recommended." },
    Model { id: "small.en", name: "Whisper small (English)", file: "ggml-small.en-q5_1.bin", size: 190_098_681, note: "Slower, catches more in noisy or accented speech." },
];
pub const DEFAULT_MODEL: &str = "base.en";

fn fail(msg: impl Into<String>) -> Error {
    Error::Invalid(msg.into())
}

/// A program found on the PATH.
pub fn on_path(name: &str) -> Option<PathBuf> {
    let file = format!("{name}{EXE}");
    std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join(&file)).find(|p| p.is_file())
}

fn find_named(dir: &Path, file: &str) -> Option<PathBuf> {
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        let p = e.path();
        if p.is_dir() {
            if let Some(f) = find_named(&p, file) {
                return Some(f);
            }
        } else if p.file_name().is_some_and(|n| n == file) {
            return Some(p);
        }
    }
    None
}

#[derive(Serialize)]
pub struct ToolState {
    pub id: &'static str,
    pub name: &'static str,
    pub note: String,
    pub installed: bool,
    /// Already on this computer (not managed by the app).
    pub system: bool,
    pub supported: bool,
    pub size: u64,
}

pub struct Tools {
    root: PathBuf,
    http: reqwest::Client,
}

impl Tools {
    pub fn new(root: PathBuf) -> Self {
        let http = reqwest::Client::builder().connect_timeout(Duration::from_secs(15)).build().expect("http client");
        Self { root, http }
    }

    fn own(&self, id: &str, file: &str) -> Option<PathBuf> {
        let p = self.root.join(id).join(file);
        p.is_file().then_some(p)
    }

    pub fn ytdlp(&self) -> Option<PathBuf> {
        self.own("yt-dlp", &format!("yt-dlp{EXE}")).or_else(|| on_path("yt-dlp"))
    }
    pub fn ffmpeg(&self) -> Option<PathBuf> {
        on_path("ffmpeg").or_else(|| self.own("ffmpeg", &format!("ffmpeg{EXE}")))
    }
    pub fn whisper(&self) -> Option<PathBuf> {
        on_path("whisper-cli").or_else(|| find_named(&self.root.join("whisper").join(WHISPER_TAG), &format!("whisper-cli{EXE}")))
    }
    pub fn model(&self, id: &str) -> Option<(PathBuf, &'static Model)> {
        let m = WHISPER_MODELS.iter().find(|m| m.id == id)?;
        let p = self.root.join("models").join(m.file);
        (std::fs::metadata(&p).map(|f| f.len()).ok()? == m.size).then_some((p, m))
    }

    pub fn state(&self) -> Vec<ToolState> {
        let sys = |own: Option<PathBuf>, name: &str| own.is_none() && on_path(name).is_some();
        let mut out = vec![
            ToolState { id: "yt-dlp", name: "Video downloader (yt-dlp)", note: "Fetches captions and audio from YouTube.".into(), installed: self.ytdlp().is_some(), system: sys(self.own("yt-dlp", &format!("yt-dlp{EXE}")), "yt-dlp"), supported: ytdlp_asset().is_some(), size: 24_000_000 },
            ToolState { id: "ffmpeg", name: "Audio converter (ffmpeg)", note: "Turns audio into the form the speech model reads.".into(), installed: self.ffmpeg().is_some(), system: on_path("ffmpeg").is_some(), supported: ffmpeg_asset().is_some(), size: 178_000_000 },
            ToolState { id: "whisper", name: "Speech engine (whisper.cpp)", note: "Listens to audio on this computer. Nothing is uploaded.".into(), installed: self.whisper().is_some(), system: on_path("whisper-cli").is_some(), supported: whisper_asset().is_some(), size: 8_200_000 },
        ];
        for m in WHISPER_MODELS {
            out.push(ToolState { id: m.id, name: m.name, note: m.note.into(), installed: self.model(m.id).is_some(), system: false, supported: true, size: m.size });
        }
        out
    }

    pub fn remove(&self, id: &str) -> Result<()> {
        let path = match id {
            "yt-dlp" | "ffmpeg" => self.root.join(id),
            "whisper" => self.root.join("whisper"),
            m => self.root.join("models").join(WHISPER_MODELS.iter().find(|x| x.id == m).ok_or_else(|| fail("Unknown tool."))?.file),
        };
        if path.is_dir() {
            std::fs::remove_dir_all(path)?;
        } else if path.exists() {
            std::fs::remove_file(path)?;
        }
        Ok(())
    }

    pub async fn install(&self, id: &str, cancel: &AtomicBool, progress: impl FnMut(u64, u64)) -> Result<()> {
        match id {
            "yt-dlp" => {
                let (file, url) = ytdlp_asset().ok_or_else(|| fail("There is no downloader build for this computer."))?;
                let dest = self.root.join("yt-dlp").join(format!("yt-dlp{EXE}"));
                // The program updates itself often; always take the newest copy when installing.
                std::fs::remove_file(&dest).ok();
                download::fetch(&self.http, &url, &dest, 0, cancel, progress).await?;
                make_executable(&dest)?;
                let _ = file;
                Ok(())
            }
            "ffmpeg" => {
                let (name, url) = ffmpeg_asset().ok_or_else(|| fail("Install ffmpeg yourself on this computer (it was not found)."))?;
                let archive = self.root.join("downloads").join(name);
                download::fetch(&self.http, &url, &archive, 0, cancel, progress).await?;
                let dest = self.root.join("ffmpeg").join(format!("ffmpeg{EXE}"));
                let (a, d) = (archive.clone(), dest.clone());
                tokio::task::spawn_blocking(move || extract_one(&a, &format!("bin/ffmpeg{EXE}"), &d)).await.map_err(|e| fail(e.to_string()))??;
                std::fs::remove_file(&archive).ok();
                Ok(())
            }
            "whisper" => {
                let (name, url) = whisper_asset().ok_or_else(|| fail("There is no speech engine build for this computer yet."))?;
                let archive = self.root.join("downloads").join(&name);
                download::fetch(&self.http, &url, &archive, 0, cancel, progress).await?;
                let into = self.root.join("whisper").join(WHISPER_TAG);
                std::fs::remove_dir_all(&into).ok();
                let (a, i) = (archive.clone(), into.clone());
                tokio::task::spawn_blocking(move || download::extract(&a, &i)).await.map_err(|e| fail(e.to_string()))??;
                std::fs::remove_file(&archive).ok();
                match find_named(&into, &format!("whisper-cli{EXE}")) {
                    Some(bin) => make_executable(&bin),
                    None => {
                        std::fs::remove_dir_all(&into).ok();
                        Err(fail("The speech engine download didn't contain the program. Try again."))
                    }
                }
            }
            m => {
                let model = WHISPER_MODELS.iter().find(|x| x.id == m).ok_or_else(|| fail("Unknown tool."))?;
                let url = format!("https://huggingface.co/ggerganov/whisper.cpp/resolve/main/{}", model.file);
                download::fetch(&self.http, &url, &self.root.join("models").join(model.file), model.size, cancel, progress).await
            }
        }
    }
}

#[cfg(unix)]
fn make_executable(p: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755))?;
    Ok(())
}
#[cfg(not(unix))]
fn make_executable(_: &Path) -> Result<()> {
    Ok(())
}

/// Pull one file out of a zip (the ffmpeg download is huge, only one program in it is needed).
fn extract_one(archive: &Path, ends_with: &str, dest: &Path) -> Result<()> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(archive)?).map_err(|e| fail(format!("The download is damaged: {e}")))?;
    let idx = (0..zip.len()).find(|&i| zip.name_for_index(i).is_some_and(|n| n.ends_with(ends_with))).ok_or_else(|| fail("The download didn't contain the program. Try again."))?;
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut out = std::fs::File::create(dest)?;
    std::io::copy(&mut zip.by_index(idx).map_err(|e| fail(e.to_string()))?, &mut out)?;
    make_executable(dest)
}

fn ytdlp_asset() -> Option<(&'static str, String)> {
    let file = if cfg!(windows) { "yt-dlp.exe" } else if cfg!(target_os = "macos") { "yt-dlp_macos" } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) { "yt-dlp_linux" } else { return None };
    Some((file, format!("https://github.com/yt-dlp/yt-dlp/releases/latest/download/{file}")))
}

fn ffmpeg_asset() -> Option<(&'static str, String)> {
    if cfg!(all(windows, target_arch = "x86_64")) {
        let n = "ffmpeg-master-latest-win64-lgpl.zip";
        return Some((n, format!("https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/{n}")));
    }
    None // on Mac and Linux ffmpeg is installed with the system's package manager
}

fn whisper_asset() -> Option<(String, String)> {
    let name = if cfg!(all(windows, target_arch = "x86_64")) { "whisper-bin-x64.zip" } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) { "whisper-bin-ubuntu-x64.tar.gz" } else { return None };
    Some((name.into(), format!("https://github.com/ggml-org/whisper.cpp/releases/download/{WHISPER_TAG}/{name}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_have_unique_ids_and_files_and_the_default_exists() {
        assert!(WHISPER_MODELS.iter().any(|m| m.id == DEFAULT_MODEL));
        let mut ids: Vec<_> = WHISPER_MODELS.iter().map(|m| (m.id, m.file)).collect();
        ids.sort();
        assert!(ids.windows(2).all(|w| w[0].0 != w[1].0 && w[0].1 != w[1].1));
    }

    #[test]
    fn a_model_counts_as_installed_only_when_complete() {
        let dir = std::env::temp_dir().join(format!("tools-test-{}", std::process::id()));
        let tools = Tools::new(dir.clone());
        assert!(tools.model("base.en").is_none());
        std::fs::create_dir_all(dir.join("models")).unwrap();
        std::fs::write(dir.join("models").join(WHISPER_MODELS[0].file), b"short").unwrap();
        assert!(tools.model("base.en").is_none(), "a partial file isn't a model");
        assert!(tools.model("nope").is_none());
        std::fs::remove_dir_all(dir).ok();
    }
}
