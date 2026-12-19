use std::fs;
use std::path::{Path, PathBuf};

use chudcord_core::{
    config::AppConfig,
    identity::LocalIdentity,
    theme::ChudTheme,
};

use crate::{StorageError, StorageResult};

/// Loads or initializes the local cryptographic identity (`identity.json`).
pub struct IdentityStore;

impl IdentityStore {
    pub fn load_or_create(path: &Path) -> StorageResult<LocalIdentity> {
        if path.is_file() {
            let raw = fs::read_to_string(path)?;
            let id: LocalIdentity = serde_json::from_str(&raw)
                .map_err(|e| StorageError::Serialization(e.to_string()))?;
            id.certificate.verify()?;
            Ok(id)
        } else {
            let host = std::env::var("COMPUTERNAME")
                .or_else(|_| std::env::var("HOSTNAME"))
                .unwrap_or_else(|_| "ChudCord-PC".into());
            let id = LocalIdentity::generate(host);
            Self::save(path, &id)?;
            Ok(id)
        }
    }

    pub fn save(path: &Path, identity: &LocalIdentity) -> StorageResult<()> {
        let json = serde_json::to_string_pretty(identity)
            .map_err(|e| StorageError::Serialization(e.to_string()))?;
        fs::write(path, json)?;
        Ok(())
    }
}

/// Loads and persists `config.toml`.
pub struct ConfigStore;

impl ConfigStore {
    pub fn load_or_default(path: &Path) -> StorageResult<AppConfig> {
        if path.is_file() {
            let raw = fs::read_to_string(path)?;
            Ok(AppConfig::from_toml(&raw)?)
        } else {
            let cfg = AppConfig::default();
            Self::save(path, &cfg)?;
            Ok(cfg)
        }
    }

    pub fn save(path: &Path, config: &AppConfig) -> StorageResult<()> {
        let toml_str = config.to_toml()?;
        fs::write(path, toml_str)?;
        Ok(())
    }
}

/// Manages built-in theme presets and user `.toml` themes in `<data_dir>/themes/`.
pub struct ThemeStore {
    dir: PathBuf,
}

impl ThemeStore {
    pub fn open(dir: PathBuf) -> StorageResult<Self> {
        fs::create_dir_all(&dir)?;
        Ok(Self { dir })
    }

    pub fn load_all(&self) -> Vec<ChudTheme> {
        let mut themes = ChudTheme::built_in_presets();
        if let Ok(entries) = fs::read_dir(&self.dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) == Some("toml") {
                    if let Ok(raw) = fs::read_to_string(&path) {
                        if let Ok(theme) = ChudTheme::from_toml(&raw) {
                            if let Some(existing) = themes.iter_mut().find(|t| t.name == theme.name)
                            {
                                *existing = theme;
                            } else {
                                themes.push(theme);
                            }
                        }
                    }
                }
            }
        }
        themes
    }

    pub fn save_theme(&self, theme: &ChudTheme) -> StorageResult<PathBuf> {
        let slug: String = theme
            .name
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '_'
                }
            })
            .collect();
        let path = self.dir.join(format!("{slug}.toml"));
        fs::write(&path, theme.to_toml()?)?;
        Ok(path)
    }

    pub fn import_from_file(&self, source: &Path) -> StorageResult<ChudTheme> {
        let raw = fs::read_to_string(source)?;
        let theme = ChudTheme::from_toml(&raw)?;
        self.save_theme(&theme)?;
        Ok(theme)
    }
}
