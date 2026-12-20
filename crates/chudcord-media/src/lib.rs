//! Cross-platform pure-Rust media engines for ChudCord:
//! - Live P2P voice (`cpal` WASAPI/CoreAudio/PipeWire + `nnnoiseless` RNNoise + `rusty-opus`)
//! - Ultra-low-latency 60fps screen & window sharing (`xcap` persistent DXGI + `fast_image_resize` AVX2
//!   + `rayon` parallel SIMD Tile-Delta/Strip JPEG codec + WASAPI system-audio loopback)
//! - Audio cue playback (`rodio` custom `.wav`/`.ogg` + synthesized Discord-style chimes)

pub mod camera;
pub mod clips;
pub mod screen;
pub mod sounds;
pub mod voice;

use std::sync::Arc;

use chudcord_core::identity::UserId;
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use camera::{apply_video_background, CameraDeviceInfo, VideoBackgroundMode, WebcamEngine};
pub use clips::{encode_pcm_wav, ClipBuffer, ClipMeta, ExportedClip};
pub use screen::{
    CapturedThumbnail, ScreenShareEngine, StreamOutboundPacket, TileVideoDecoder, VideoFrameCodec,
};
pub use sounds::{SoundCue, SoundPlayer};
pub use voice::{
    decode_audio_to_stereo_48k, decode_opus_stereo_frame, encode_opus_stereo_frame,
    synthesize_entrance_pcm, voice_sample_rate, VoiceEngine, VoiceSettingsSnapshot,
};

#[derive(Debug, Error)]
pub enum MediaError {
    #[error("audio device error: {0}")]
    AudioDevice(String),
    #[error("screen capture error: {0}")]
    ScreenCapture(String),
    #[error("camera error: {0}")]
    Camera(String),
    #[error("clip error: {0}")]
    Clip(String),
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
    pub const QHD_30: Self = Self {
        width: 2560,
        height: 1440,
        fps: 30,
        bitrate_kbps: 10_000,
    };
    pub const QHD_60: Self = Self {
        width: 2560,
        height: 1440,
        fps: 60,
        bitrate_kbps: 14_000,
    };
    pub const UHD_30: Self = Self {
        width: 3840,
        height: 2160,
        fps: 30,
        bitrate_kbps: 16_000,
    };
    pub const UHD_60: Self = Self {
        width: 3840,
        height: 2160,
        fps: 60,
        bitrate_kbps: 24_000,
    };

    pub fn from_height_fps(height: u32, fps: u32) -> Self {
        match (height, fps) {
            (h, 60) if h >= 2160 => Self::UHD_60,
            (h, _) if h >= 2160 => Self::UHD_30,
            (h, 60) if h >= 1440 => Self::QHD_60,
            (h, _) if h >= 1440 => Self::QHD_30,
            (h, 60) if h >= 1080 => Self::FHD_60,
            (h, _) if h >= 1080 => Self::FHD_30,
            (_, 60) => Self::HD_60,
            _ => Self::HD_30,
        }
    }

    pub fn source_preset(src_w: u32, src_h: u32, fps: u32) -> Self {
        let clamped_w = ((src_w.clamp(640, 3840) / 16) * 16).max(640);
        let clamped_h = ((src_h.clamp(368, 2160) / 16) * 16).max(368);
        let base = Self::from_height_fps(clamped_h, fps);
        Self {
            width: clamped_w,
            height: clamped_h,
            fps: fps.clamp(15, 60),
            bitrate_kbps: base.bitrate_kbps,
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
    #[serde(default)]
    pub is_webcam: bool,
}

impl VideoPacket {
    pub fn payload_bytes_len(&self) -> usize {
        self.tiles.iter().map(|t| t.jpeg_bytes.len() + 12).sum()
    }
}

/// Compact `"CHV1"` binary header + tile payloads for zero-base64 WebView video streaming.
/// Header (24 bytes LE):
/// - `magic: u32` (`0x43485631`)
/// - `width: u16`, `height: u16`, `fps_x10: u16`
/// - `bitrate_kbps: u32`, `frame_index: u32`
/// - `flags: u8` (bit 0 = is_keyframe, bit 1 = is_webcam)
/// - `hop_count: u8`, `tile_count: u16`, `reserved: u16`
/// Followed by `tile_count` tiles: `[x: u16, y: u16, w: u16, h: u16, jpeg_len: u32, jpeg_bytes...]`
pub fn pack_video_packet_binary(
    packet: &VideoPacket,
    fps_x10: u16,
    bitrate_kbps: u32,
    hop_count: u8,
) -> Vec<u8> {
    let total_payload: usize = packet.tiles.iter().map(|t| 12 + t.jpeg_bytes.len()).sum();
    let mut out = Vec::with_capacity(24 + total_payload);
    out.extend_from_slice(&0x4348_5631u32.to_le_bytes()); // "1VHC" -> LE 0x43485631
    out.extend_from_slice(&(packet.width.min(u16::MAX as u32) as u16).to_le_bytes());
    out.extend_from_slice(&(packet.height.min(u16::MAX as u32) as u16).to_le_bytes());
    out.extend_from_slice(&fps_x10.to_le_bytes());
    out.extend_from_slice(&bitrate_kbps.to_le_bytes());
    out.extend_from_slice(&(packet.frame_index as u32).to_le_bytes());
    let mut flags = 0u8;
    if packet.is_keyframe {
        flags |= 1;
    }
    if packet.is_webcam {
        flags |= 2;
    }
    out.push(flags);
    out.push(hop_count);
    out.extend_from_slice(&(packet.tiles.len().min(u16::MAX as usize) as u16).to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    for tile in &packet.tiles {
        out.extend_from_slice(&tile.x.to_le_bytes());
        out.extend_from_slice(&tile.y.to_le_bytes());
        out.extend_from_slice(&tile.w.to_le_bytes());
        out.extend_from_slice(&tile.h.to_le_bytes());
        out.extend_from_slice(&(tile.jpeg_bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(&tile.jpeg_bytes);
    }
    out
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
    pub is_webcam: bool,
}

pub trait AudioBackend: Send + Sync {
    fn list_input_devices(&self) -> MediaResult<Vec<AudioDeviceInfo>>;
    fn list_output_devices(&self) -> MediaResult<Vec<AudioDeviceInfo>>;
}

pub trait ScreenCaptureBackend: Send + Sync {
    fn list_sources(&self) -> MediaResult<Vec<CaptureSourceInfo>>;
}
