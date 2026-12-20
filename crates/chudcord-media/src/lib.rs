//! Cross-platform pure-Rust media engines for ChudCord:
//! - Live P2P voice (`cpal` WASAPI/CoreAudio/PipeWire + `nnnoiseless` RNNoise + `rusty-opus`)
//! - Ultra-low-latency 60fps screen & window sharing (`xcap` persistent DXGI + `fast_image_resize` AVX2
//!   + `rayon` parallel SIMD Tile-Delta/Strip JPEG codec + WASAPI system-audio loopback)
//! - Audio cue playback (`rodio` custom `.wav`/`.ogg` + synthesized Discord-style chimes)

pub mod screen;
pub mod sounds;
pub mod voice;

use std::sync::Arc;

use chudcord_core::identity::UserId;
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use screen::{
    CapturedThumbnail, ScreenShareEngine, StreamOutboundPacket, TileVideoDecoder,
};
pub use sounds::{SoundCue, SoundPlayer};
pub use voice::{VoiceEngine, VoiceSettingsSnapshot};

#[derive(Debug, Error)]
pub enum MediaError {
    #[error("audio device error: {0}")]
    AudioDevice(String),
    #[error("screen capture error: {0}")]
    ScreenCapture(String),
    #[error("codec error: {0}")]
    Codec(String),
}

pub type MediaResult<T> = Result<T, MediaError>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioDeviceInfo {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

impl std::fmt::Display for AudioDeviceInfo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.is_default {
            write!(f, "{} (Default)", self.name)
        } else {
            f.write_str(&self.name)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptureSourceInfo {
    pub id: String,
    pub title: String,
    pub app_name: String,
    pub is_monitor: bool,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct VideoPreset {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub bitrate_kbps: u32,
}

impl VideoPreset {
    pub const HD_30: Self = Self {
        width: 1280,
        height: 720,
        fps: 30,
        bitrate_kbps: 3_000,
    };
    pub const HD_60: Self = Self {
        width: 1280,
        height: 720,
        fps: 60,
        bitrate_kbps: 5_000,
    };
    pub const FHD_30: Self = Self {
        width: 1920,
        height: 1080,
        fps: 30,
        bitrate_kbps: 5_500,
    };
    pub const FHD_60: Self = Self {
        width: 1920,
        height: 1080,
        fps: 60,
        bitrate_kbps: 8_500,
    };

    pub fn from_height_fps(height: u32, fps: u32) -> Self {
        match (height, fps) {
            (1080, 60) => Self::FHD_60,
            (1080, _) => Self::FHD_30,
            (_, 60) => Self::HD_60,
            _ => Self::HD_30,
        }
    }
}

/// Encoded Opus voice datagram frame transmitted over Iroh QUIC unreliable datagrams (Postcard binary).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoicePacket {
    pub space_id: String,
    pub channel_id: String,
    pub sender: UserId,
    pub sequence: u32,
    pub timestamp_ms: u32,
    pub opus_payload: Vec<u8>,
}

/// Single encoded rectangular region (either a keyframe horizontal strip or a dirty 128×64 tile).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncodedVideoTile {
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
    pub jpeg_bytes: Vec<u8>,
}

/// High-FPS binary video frame packet (keyframe parallel strips OR dirty 128×64 tiles).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoPacket {
    pub space_id: String,
    pub channel_id: String,
    pub broadcaster: UserId,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub frame_index: u64,
    pub is_keyframe: bool,
    pub tiles: Vec<EncodedVideoTile>,
}

impl VideoPacket {
    pub fn payload_bytes_len(&self) -> usize {
        self.tiles.iter().map(|t| t.jpeg_bytes.len() + 12).sum()
    }
}

/// Encoded stereo Opus system-audio packet accompanying a screen share stream.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamAudioPacket {
    pub space_id: String,
    pub channel_id: String,
    pub broadcaster: UserId,
    pub sequence: u32,
    pub opus_payload: Vec<u8>,
}

/// Zero-copy shared decoded video frame (`Arc<Vec<u8>>` avoids 8MB clones across threads).
#[derive(Debug, Clone)]
pub struct DecodedVideoFrame {
    pub broadcaster: UserId,
    pub width: u32,
    pub height: u32,
    pub rgba: Arc<Vec<u8>>,
    pub frame_index: u64,
    pub fps_estimate: f32,
    pub bitrate_kbps: u32,
}

pub trait AudioBackend: Send + Sync {
    fn list_input_devices(&self) -> MediaResult<Vec<AudioDeviceInfo>>;
    fn list_output_devices(&self) -> MediaResult<Vec<AudioDeviceInfo>>;
}

pub trait ScreenCaptureBackend: Send + Sync {
    fn list_sources(&self) -> MediaResult<Vec<CaptureSourceInfo>>;
}
