//! Cross-platform pure-Rust media engines for ChudCord:
//! - Live P2P voice (`cpal` WASAPI/CoreAudio/PipeWire + `nnnoiseless` RNNoise + `rusty-opus`)
//! - Live screen & window sharing (`xcap` + `rusty_h264` + WASAPI system-audio loopback)
//! - Audio cue playback (`rodio` custom `.wav`/`.ogg` + synthesized Discord-style chimes)

pub mod screen;
pub mod sounds;
pub mod voice;

use chudcord_core::identity::UserId;
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use screen::{
    CapturedThumbnail, DecodedVideoFrame, H264VideoDecoder, ScreenShareEngine,
    StreamOutboundPacket,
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
        bitrate_kbps: 2_200,
    };
    pub const HD_60: Self = Self {
        width: 1280,
        height: 720,
        fps: 60,
        bitrate_kbps: 3_500,
    };
    pub const FHD_30: Self = Self {
        width: 1920,
        height: 1080,
        fps: 30,
        bitrate_kbps: 4_000,
    };
    pub const FHD_60: Self = Self {
        width: 1920,
        height: 1080,
        fps: 60,
        bitrate_kbps: 5_500,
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

/// Encoded Opus voice datagram frame transmitted over Iroh QUIC unreliable datagrams.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoicePacket {
    pub space_id: String,
    pub channel_id: String,
    pub sender: UserId,
    pub sequence: u32,
    pub timestamp_ms: u32,
    pub opus_payload: Vec<u8>,
}

/// Encoded H.264 Annex-B video access unit transmitted over direct P2P or 2-hop peer-relay tree.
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
    pub nal_payload: Vec<u8>,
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

pub trait AudioBackend: Send + Sync {
    fn list_input_devices(&self) -> MediaResult<Vec<AudioDeviceInfo>>;
    fn list_output_devices(&self) -> MediaResult<Vec<AudioDeviceInfo>>;
}

pub trait ScreenCaptureBackend: Send + Sync {
    fn list_sources(&self) -> MediaResult<Vec<CaptureSourceInfo>>;
}
