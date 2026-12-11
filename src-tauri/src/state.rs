//! App-wide state: the open hub (None until first-launch setup is done) and
//! where we remember which folder the user chose.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use studyhub_core::{Error, Hub, Result};

pub struct AppState {
    pub hub: Mutex<Option<Hub>>,
    pub config_file: PathBuf,
}

#[derive(Serialize, Deserialize)]
pub struct Config {
    pub data_dir: PathBuf,
}

impl AppState {
    pub fn new(config_file: PathBuf) -> Self {
        Self { hub: Mutex::new(None), config_file }
    }

    /// Open the hub remembered from an earlier launch, if there is one.
    pub fn load_saved(&self) -> Result<()> {
        if let Some(cfg) = read_config(&self.config_file) {
            *self.hub.lock().unwrap() = Some(Hub::open(&cfg.data_dir)?);
        }
        Ok(())
    }

    pub fn configure(&self, data_dir: &Path) -> Result<()> {
        let hub = Hub::open(data_dir)?;
        if let Some(dir) = self.config_file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let cfg = Config { data_dir: data_dir.to_path_buf() };
        std::fs::write(&self.config_file, serde_json::to_vec_pretty(&cfg).map_err(|e| Error::Invalid(e.to_string()))?)?;
        *self.hub.lock().unwrap() = Some(hub);
        Ok(())
    }

    /// Run `f` against the open hub.
    pub fn with_hub<T>(&self, f: impl FnOnce(&Hub) -> Result<T>) -> Result<T> {
        let guard = self.hub.lock().unwrap();
        let hub = guard.as_ref().ok_or_else(|| Error::Invalid("Setup isn't finished yet.".into()))?;
        f(hub)
    }

    pub fn data_dir(&self) -> Option<PathBuf> {
        read_config(&self.config_file).map(|c| c.data_dir)
    }
}

fn read_config(path: &Path) -> Option<Config> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}
