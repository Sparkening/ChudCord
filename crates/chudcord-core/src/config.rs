use serde::{Deserialize, Serialize};

use crate::{CoreError, CoreResult};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NetworkConfig {
    /// When true, forces traffic through relays to hide direct IP addresses from peers.
    pub relay_only_ip_privacy: bool,
    /// Upload cap in kbps (0 = unlimited).
    pub upload_cap_kbps: u32,
    /// Download cap in kbps (0 = unlimited).
    pub download_cap_kbps: u32,
}

impl Default for NetworkConfig {
    fn default() -> Self {
        Self {
            relay_only_ip_privacy: false,
            upload_cap_kbps: 0,
            download_cap_kbps: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StorageConfig {
    /// Max local P2P blob cache size in MiB before LRU pruning.
    pub max_blob_cache_mb: u32,
    /// Auto-fetch image/file attachments smaller than this threshold (MiB).
    pub auto_download_max_mb: u32,
}

impl Default for StorageConfig {
    fn default() -> Self {
        Self {
            max_blob_cache_mb: 512,
            auto_download_max_mb: 10,
        }
    }
}

fn default_opus_bitrate() -> u32 {
    384
}

fn default_stream_volume() -> f32 {
    0.85
}

fn default_video_bg() -> String {
    "none".into()
}

fn default_clip_buffer_secs() -> u32 {
    60
}

fn default_save_clip_keybind() -> String {
    "Alt+C".into()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioConfig {
    pub input_device: Option<String>,
    pub output_device: Option<String>,
    pub input_volume: f32,
    pub output_volume: f32,
    #[serde(default = "default_stream_volume")]
    pub stream_volume: f32,
    pub vad_threshold_db: f32,
    pub push_to_talk: bool,
    pub rnnoise_enabled: bool,
    #[serde(default = "default_opus_bitrate")]
    pub opus_bitrate_kbps: u32,
    #[serde(default)]
    pub entrance_sound: Option<String>,
    #[serde(default)]
    pub server_entrance_sounds: std::collections::BTreeMap<String, String>,
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            input_device: None,
            output_device: None,
            input_volume: 1.0,
            output_volume: 1.0,
            stream_volume: 0.85,
            vad_threshold_db: -42.0,
            push_to_talk: false,
            rnnoise_enabled: true,
            opus_bitrate_kbps: 384,
            entrance_sound: None,
            server_entrance_sounds: std::collections::BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VideoConfig {
    pub preferred_height: u32,
    pub preferred_fps: u32,
    pub hardware_encoding: bool,
    pub capture_system_audio: bool,
    #[serde(default = "default_video_bg")]
    pub video_background: String,
    #[serde(default)]
    pub custom_background_blob: Option<String>,
    #[serde(default)]
    pub preferred_camera_index: Option<u32>,
    #[serde(default = "default_true")]
    pub clips_enabled: bool,
    #[serde(default = "default_clip_buffer_secs")]
    pub clip_buffer_secs: u32,
}

impl Default for VideoConfig {
    fn default() -> Self {
        Self {
            preferred_height: 1080,
            preferred_fps: 60,
            hardware_encoding: true,
            capture_system_audio: true,
            video_background: "none".into(),
            custom_background_blob: None,
            preferred_camera_index: None,
            clips_enabled: true,
            clip_buffer_secs: 60,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeybindConfig {
    pub toggle_mute: String,
    pub toggle_deafen: String,
    pub push_to_talk: String,
    pub quick_switcher: String,
    pub search_messages: String,
    #[serde(default = "default_save_clip_keybind")]
    pub save_clip: String,
}

impl Default for KeybindConfig {
    fn default() -> Self {
        Self {
            toggle_mute: "Ctrl+Shift+M".into(),
            toggle_deafen: "Ctrl+Shift+D".into(),
            push_to_talk: "Mouse4".into(),
            quick_switcher: "Ctrl+K".into(),
            search_messages: "Ctrl+F".into(),
            save_clip: "Alt+C".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GeneralConfig {
    pub minimize_to_tray: bool,
    pub start_on_boot: bool,
    pub desktop_notifications: bool,
    pub custom_sounds_enabled: bool,
    pub show_member_list: bool,
    #[serde(default)]
    pub reduced_motion: bool,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            minimize_to_tray: true,
            start_on_boot: false,
            desktop_notifications: true,
            custom_sounds_enabled: true,
            show_member_list: true,
            reduced_motion: false,
        }
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RegisteredGame {
    pub name: String,
    pub process_name: String,
    pub enabled: bool,
    pub last_played_ms: i64,
    #[serde(default)]
    pub verified: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProfileConnection {
    pub service: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProfileWidgetsConfig {
    #[serde(default)]
    pub favourite_game: Option<String>,
    #[serde(default)]
    pub favourite_tags: Vec<String>,
    #[serde(default)]
    pub liked_games: Vec<String>,
    #[serde(default)]
    pub wishlist_games: Vec<String>,
    #[serde(default)]
    pub connections: Vec<ProfileConnection>,
    #[serde(default = "default_true")]
    pub show_activity_status: bool,
}

impl Default for ProfileWidgetsConfig {
    fn default() -> Self {
        Self {
            favourite_game: None,
            favourite_tags: vec!["Open to play".into(), "Love it".into()],
            liked_games: Vec::new(),
            wishlist_games: Vec::new(),
            connections: Vec::new(),
            show_activity_status: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppConfig {
    pub active_theme: String,
    #[serde(default)]
    pub network: NetworkConfig,
    #[serde(default)]
    pub storage: StorageConfig,
    #[serde(default)]
    pub audio: AudioConfig,
    #[serde(default)]
    pub video: VideoConfig,
    #[serde(default)]
    pub keybinds: KeybindConfig,
    #[serde(default)]
    pub general: GeneralConfig,
    #[serde(default)]
    pub registered_games: Vec<RegisteredGame>,
    #[serde(default)]
    pub profile_widgets: ProfileWidgetsConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            active_theme: "Discord Dark".into(),
            network: NetworkConfig::default(),
            storage: StorageConfig::default(),
            audio: AudioConfig::default(),
            video: VideoConfig::default(),
            keybinds: KeybindConfig::default(),
            general: GeneralConfig::default(),
            registered_games: Vec::new(),
            profile_widgets: ProfileWidgetsConfig::default(),
        }
    }
}

impl AppConfig {
    pub fn to_toml(&self) -> CoreResult<String> {
        toml::to_string_pretty(self).map_err(|e| CoreError::Serialization(e.to_string()))
    }

    pub fn from_toml(raw: &str) -> CoreResult<Self> {
        toml::from_str(raw)
            .map_err(|e| CoreError::InvalidFormat(format!("invalid config TOML: {e}")))
    }
}
