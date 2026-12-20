pub mod blobs;
pub mod db;
pub mod files;

use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use thiserror::Error;

pub use blobs::BlobStore;
pub use db::Database;
pub use files::{ConfigStore, IdentityStore, ThemeStore};

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("core error: {0}")]
    Core(#[from] chudcord_core::CoreError),
    #[error("serialization error: {0}")]
    Serialization(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("blob integrity mismatch: {0}")]
    Integrity(String),
}

pub type StorageResult<T> = Result<T, StorageError>;

/// Standardized data directory layout (supports portable custom data directories via CLI/env).
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub root: PathBuf,
}

impl AppPaths {
    pub fn default_system() -> StorageResult<Self> {
        if let Ok(custom) = std::env::var("CHUDCORD_DATA_DIR") {
            if !custom.trim().is_empty() {
                return Self::from_root(PathBuf::from(custom));
            }
        }
        let proj = ProjectDirs::from("org", "chudcord", "ChudCord")
            .ok_or_else(|| StorageError::NotFound("could not resolve OS data directory".into()))?;
        Self::from_root(proj.data_local_dir().to_path_buf())
    }

    pub fn from_root(root: PathBuf) -> StorageResult<Self> {
        std::fs::create_dir_all(&root)?;
        std::fs::create_dir_all(root.join("blobs"))?;
        std::fs::create_dir_all(root.join("themes"))?;
        Ok(Self { root })
    }

    pub fn db_path(&self) -> PathBuf {
        self.root.join("chudcord.db")
    }

    pub fn identity_path(&self) -> PathBuf {
        self.root.join("identity.json")
    }

    pub fn config_path(&self) -> PathBuf {
        self.root.join("config.toml")
    }

    pub fn blobs_dir(&self) -> PathBuf {
        self.root.join("blobs")
    }

    pub fn themes_dir(&self) -> PathBuf {
        self.root.join("themes")
    }

    pub fn root_dir(&self) -> &Path {
        &self.root
    }
}
