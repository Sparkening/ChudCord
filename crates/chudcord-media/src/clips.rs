use std::collections::VecDeque;
use std::sync::{
    atomic::{AtomicBool, AtomicU32, Ordering},
    Mutex,
};
use std::time::{SystemTime, UNIX_EPOCH};

use fast_image_resize::Resizer;
use jpeg_encoder::{ColorType as JpegInColor, Encoder as JpegEncoder, SamplingFactor};
use serde::{Deserialize, Serialize};

use crate::screen::simd_resize_rgba;
use crate::{MediaError, MediaResult};

const MAX_VIDEO_RING_BYTES: usize = 48 * 1024 * 1024;
const MAX_AUDIO_RING_BYTES: usize = 12 * 1024 * 1024;
const MIN_VIDEO_INTERVAL_MS: u64 = 66; // <= 15 fps rolling buffer
const SAMPLE_RATE_HZ: u32 = 48_000;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Debug, Clone)]
struct ClipVideoFrame {
    timestamp_ms: u64,
    width: u16,
    height: u16,
    jpeg_bytes: Vec<u8>,
}

#[derive(Debug, Clone)]
struct ClipAudioChunk {
    timestamp_ms: u64,
    pcm_i16_stereo: Vec<i16>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipMeta {
    pub duration_ms: u64,
    pub width: u16,
    pub height: u16,
    pub frame_count: u32,
    pub has_audio: bool,
}

#[derive(Debug, Clone)]
pub struct ExportedClip {
    pub bytes: Vec<u8>,
    pub mime: &'static str,
    pub extension: &'static str,
    pub duration_ms: u64,
    pub width: u16,
    pub height: u16,
    pub frame_count: u32,
    pub has_audio: bool,
}

struct ClipRingState {
    video: VecDeque<ClipVideoFrame>,
    video_bytes: usize,
    last_video_ms: u64,
    audio: VecDeque<ClipAudioChunk>,
    audio_bytes: usize,
}

/// Bounded in-memory rolling ring buffer for Clips capture (active stream video + 48kHz stereo audio).
/// Exports standards-compliant RIFF AVI (MJPEG + PCM16 stereo) when video frames are present,
/// or RIFF WAV (PCM16 stereo) for audio-only voice clips.
pub struct ClipBuffer {
    enabled: AtomicBool,
    max_duration_secs: AtomicU32,
    state: Mutex<ClipRingState>,
}

impl Default for ClipBuffer {
    fn default() -> Self {
        Self::new(true, 30)
    }
}

impl ClipBuffer {
    pub fn new(enabled: bool, max_duration_secs: u32) -> Self {
        Self {
            enabled: AtomicBool::new(enabled),
            max_duration_secs: AtomicU32::new(max_duration_secs.clamp(15, 60)),
            state: Mutex::new(ClipRingState {
                video: VecDeque::new(),
                video_bytes: 0,
                last_video_ms: 0,
                audio: VecDeque::new(),
                audio_bytes: 0,
            }),
        }
    }

    pub fn set_config(&self, enabled: bool, max_duration_secs: u32) {
        self.enabled.store(enabled, Ordering::Relaxed);
        self.max_duration_secs
            .store(max_duration_secs.clamp(15, 60), Ordering::Relaxed);
        if !enabled {
            self.clear();
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    pub fn max_duration_secs(&self) -> u32 {
        self.max_duration_secs.load(Ordering::Relaxed)
    }

    pub fn clear(&self) {
        if let Ok(mut st) = self.state.lock() {
            st.video.clear();
            st.video_bytes = 0;
            st.audio.clear();
            st.audio_bytes = 0;
        }
    }

    pub fn push_video_rgba(&self, rgba: &[u8], w: u32, h: u32) {
        if !self.enabled.load(Ordering::Relaxed) || w == 0 || h == 0 {
            return;
        }
        let ts = now_ms();
        {
            let Ok(st) = self.state.lock() else {
                return;
            };
            if ts.saturating_sub(st.last_video_ms) < MIN_VIDEO_INTERVAL_MS {
                return;
            }
        }
        self.push_video_rgba_at(rgba, w, h, ts);
    }

    pub fn push_video_rgba_at(&self, rgba: &[u8], w: u32, h: u32, timestamp_ms: u64) {
        if !self.enabled.load(Ordering::Relaxed)
            || w == 0
            || h == 0
            || rgba.len() < (w as usize) * (h as usize) * 4
        {
            return;
        }
        let (cw, ch, buf) = if w > 1280 || h > 720 {
            let scale = (1280.0 / w as f32).min(720.0 / h as f32);
            let nw = (((w as f32 * scale) as u32 / 16) * 16).max(160);
            let nh = (((h as f32 * scale) as u32 / 16) * 16).max(96);
            let mut resizer = Resizer::new();
            simd_resize_rgba(rgba, w, h, nw, nh, &mut resizer)
        } else {
            (w, h, rgba[..(w as usize) * (h as usize) * 4].to_vec())
        };

        let mut jpg = Vec::with_capacity((cw * ch / 6) as usize);
        let mut enc = JpegEncoder::new(&mut jpg, 76);
        enc.set_sampling_factor(SamplingFactor::R_4_2_0);
        if enc
            .encode(&buf, cw as u16, ch as u16, JpegInColor::Rgba)
            .is_err()
        {
            return;
        }

        let cutoff = timestamp_ms.saturating_sub(self.max_duration_secs() as u64 * 1000);
        if let Ok(mut st) = self.state.lock() {
            st.last_video_ms = timestamp_ms;
            st.video_bytes += jpg.len();
            st.video.push_back(ClipVideoFrame {
                timestamp_ms,
                width: cw as u16,
                height: ch as u16,
                jpeg_bytes: jpg,
            });
            while st.video_bytes > MAX_VIDEO_RING_BYTES
                || st.video.front().is_some_and(|f| f.timestamp_ms < cutoff)
            {
                if let Some(old) = st.video.pop_front() {
                    st.video_bytes = st.video_bytes.saturating_sub(old.jpeg_bytes.len());
                } else {
                    break;
                }
            }
        }
    }

    pub fn push_audio_stereo_48k(&self, samples: &[f32]) {
        if !self.enabled.load(Ordering::Relaxed) || samples.is_empty() {
            return;
        }
        self.push_audio_stereo_48k_at(samples, now_ms());
    }

    pub fn push_audio_stereo_48k_at(&self, samples: &[f32], timestamp_ms: u64) {
        if !self.enabled.load(Ordering::Relaxed) || samples.is_empty() {
            return;
        }
        let pcm_i16_stereo: Vec<i16> = samples
            .iter()
            .map(|&s| (s.clamp(-1.0, 1.0) * 32767.0) as i16)
            .collect();
        let bytes = pcm_i16_stereo.len() * 2;
        let cutoff = timestamp_ms.saturating_sub(self.max_duration_secs() as u64 * 1000);
        if let Ok(mut st) = self.state.lock() {
            st.audio_bytes += bytes;
            st.audio.push_back(ClipAudioChunk {
                timestamp_ms,
                pcm_i16_stereo,
            });
            while st.audio_bytes > MAX_AUDIO_RING_BYTES
                || st.audio.front().is_some_and(|c| c.timestamp_ms < cutoff)
            {
                if let Some(old) = st.audio.pop_front() {
                    st.audio_bytes = st.audio_bytes.saturating_sub(old.pcm_i16_stereo.len() * 2);
                } else {
                    break;
                }
            }
        }
    }

    pub fn export_clip(
        &self,
        trim_start_ms: Option<u64>,
        trim_end_ms: Option<u64>,
    ) -> MediaResult<ExportedClip> {
        let (video_frames, audio_chunks) = {
            let st = self
                .state
                .lock()
                .map_err(|_| MediaError::Clip("clip buffer lock poisoned".into()))?;
            (st.video.clone(), st.audio.clone())
        };

        let base_ts = video_frames
            .front()
            .map(|f| f.timestamp_ms)
            .into_iter()
            .chain(audio_chunks.front().map(|c| c.timestamp_ms))
            .min()
            .unwrap_or(0);

        let start_abs = base_ts.saturating_add(trim_start_ms.unwrap_or(0));
        let end_abs = trim_end_ms.map(|e| base_ts.saturating_add(e));

        let frames: Vec<&ClipVideoFrame> = video_frames
            .iter()
            .filter(|f| f.timestamp_ms >= start_abs && end_abs.is_none_or(|e| f.timestamp_ms <= e))
            .collect();
        let audio: Vec<i16> = audio_chunks
            .iter()
            .filter(|c| c.timestamp_ms >= start_abs && end_abs.is_none_or(|e| c.timestamp_ms <= e))
            .flat_map(|c| c.pcm_i16_stereo.iter().copied())
            .collect();

        if frames.is_empty() && audio.is_empty() {
            return Err(MediaError::Clip(
                "No recent audio or video captured yet — join voice or share screen first.".into(),
            ));
        }

        if !frames.is_empty() {
            let width = frames[0].width;
            let height = frames[0].height;
            let frame_count = frames.len() as u32;
            let duration_ms = if frames.len() >= 2 {
                frames
                    .last()
                    .unwrap()
                    .timestamp_ms
                    .saturating_sub(frames[0].timestamp_ms)
                    .max(66)
            } else {
                1000
            };
            let fps = ((frame_count as f64 / (duration_ms as f64 / 1000.0)).round() as u32)
                .clamp(1, 30);
            let bytes = mux_mjpeg_pcm_avi(&frames, &audio, width, height, fps);
            Ok(ExportedClip {
                bytes,
                mime: "video/x-msvideo",
                extension: "avi",
                duration_ms,
                width,
                height,
                frame_count,
                has_audio: !audio.is_empty(),
            })
        } else {
            let duration_ms = ((audio.len() / 2) as u64 * 1000) / SAMPLE_RATE_HZ as u64;
            let bytes = encode_pcm_wav(&audio, SAMPLE_RATE_HZ, 2);
            Ok(ExportedClip {
                bytes,
                mime: "audio/wav",
                extension: "wav",
                duration_ms: duration_ms.max(100),
                width: 0,
                height: 0,
                frame_count: 0,
                has_audio: true,
            })
        }
    }
}

/// Pure-Rust standards-compliant RIFF AVI muxer (MJPEG `00dc` video + optional 48kHz 16-bit stereo PCM `01wb`).
fn mux_mjpeg_pcm_avi(
    frames: &[&ClipVideoFrame],
    pcm_stereo_i16: &[i16],
    width: u16,
    height: u16,
    fps: u32,
) -> Vec<u8> {
    let has_audio = !pcm_stereo_i16.is_empty();
    let streams: u32 = if has_audio { 2 } else { 1 };
    let frame_count = frames.len() as u32;
    let usec_per_frame = 1_000_000u32 / fps.max(1);
    let max_frame_bytes = frames
        .iter()
        .map(|f| f.jpeg_bytes.len() as u32)
        .max()
        .unwrap_or(0);
    let audio_bytes_per_sec = SAMPLE_RATE_HZ * 2 * 2; // 48kHz * stereo * i16

    // 1. Build `avih` (56 bytes payload)
    let mut avih = Vec::with_capacity(56);
    avih.extend_from_slice(&usec_per_frame.to_le_bytes()); // dwMicroSecPerFrame
    avih.extend_from_slice(&(max_frame_bytes * fps.max(1)).to_le_bytes()); // dwMaxBytesPerSec
    avih.extend_from_slice(&0u32.to_le_bytes()); // dwPaddingGranularity
    avih.extend_from_slice(&0x10u32.to_le_bytes()); // dwFlags (AVIF_HASINDEX)
    avih.extend_from_slice(&frame_count.to_le_bytes()); // dwTotalFrames
    avih.extend_from_slice(&0u32.to_le_bytes()); // dwInitialFrames
    avih.extend_from_slice(&streams.to_le_bytes()); // dwStreams
    avih.extend_from_slice(&max_frame_bytes.to_le_bytes()); // dwSuggestedBufferSize
    avih.extend_from_slice(&(width as u32).to_le_bytes()); // dwWidth
    avih.extend_from_slice(&(height as u32).to_le_bytes()); // dwHeight
    avih.extend_from_slice(&[0u8; 16]); // dwReserved[4]

    // 2. Build video `strl` (LIST)
    let mut strh_v = Vec::with_capacity(56);
    strh_v.extend_from_slice(b"vids");
    strh_v.extend_from_slice(b"MJPG");
    strh_v.extend_from_slice(&0u32.to_le_bytes()); // dwFlags
    strh_v.extend_from_slice(&0u16.to_le_bytes()); // wPriority
    strh_v.extend_from_slice(&0u16.to_le_bytes()); // wLanguage
    strh_v.extend_from_slice(&0u32.to_le_bytes()); // dwInitialFrames
    strh_v.extend_from_slice(&1u32.to_le_bytes()); // dwScale
    strh_v.extend_from_slice(&fps.max(1).to_le_bytes()); // dwRate
    strh_v.extend_from_slice(&0u32.to_le_bytes()); // dwStart
    strh_v.extend_from_slice(&frame_count.to_le_bytes()); // dwLength
    strh_v.extend_from_slice(&max_frame_bytes.to_le_bytes()); // dwSuggestedBufferSize
    strh_v.extend_from_slice(&10_000u32.to_le_bytes()); // dwQuality
    strh_v.extend_from_slice(&0u32.to_le_bytes()); // dwSampleSize
    strh_v.extend_from_slice(&0i16.to_le_bytes()); // rcFrame.left
    strh_v.extend_from_slice(&0i16.to_le_bytes()); // rcFrame.top
    strh_v.extend_from_slice(&(width as i16).to_le_bytes()); // rcFrame.right
    strh_v.extend_from_slice(&(height as i16).to_le_bytes()); // rcFrame.bottom

    let mut strf_v = Vec::with_capacity(40);
    strf_v.extend_from_slice(&40u32.to_le_bytes()); // biSize
    strf_v.extend_from_slice(&(width as i32).to_le_bytes()); // biWidth
    strf_v.extend_from_slice(&(height as i32).to_le_bytes()); // biHeight
    strf_v.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
    strf_v.extend_from_slice(&24u16.to_le_bytes()); // biBitCount
    strf_v.extend_from_slice(b"MJPG"); // biCompression
    strf_v.extend_from_slice(&((width as u32) * (height as u32) * 3).to_le_bytes());
    strf_v.extend_from_slice(&[0u8; 16]); // pels/clr

    let mut strl_v = Vec::new();
    write_chunk(&mut strl_v, b"strh", &strh_v);
    write_chunk(&mut strl_v, b"strf", &strf_v);

    // 3. Build `hdrl`
    let mut hdrl = Vec::new();
    write_chunk(&mut hdrl, b"avih", &avih);
    write_list(&mut hdrl, b"strl", &strl_v);

    if has_audio {
        let total_samples = (pcm_stereo_i16.len() / 2) as u32;
        let mut strh_a = Vec::with_capacity(56);
        strh_a.extend_from_slice(b"auds");
        strh_a.extend_from_slice(&1u32.to_le_bytes()); // PCM tag
        strh_a.extend_from_slice(&0u32.to_le_bytes());
        strh_a.extend_from_slice(&0u16.to_le_bytes());
        strh_a.extend_from_slice(&0u16.to_le_bytes());
        strh_a.extend_from_slice(&0u32.to_le_bytes());
        strh_a.extend_from_slice(&4u32.to_le_bytes()); // dwScale = block align
        strh_a.extend_from_slice(&audio_bytes_per_sec.to_le_bytes()); // dwRate
        strh_a.extend_from_slice(&0u32.to_le_bytes());
        strh_a.extend_from_slice(&total_samples.to_le_bytes());
        strh_a.extend_from_slice(&(audio_bytes_per_sec / 2).to_le_bytes());
        strh_a.extend_from_slice(&0u32.to_le_bytes());
        strh_a.extend_from_slice(&4u32.to_le_bytes()); // dwSampleSize = block align
        strh_a.extend_from_slice(&[0u8; 8]); // rcFrame

        let mut strf_a = Vec::with_capacity(18);
        strf_a.extend_from_slice(&1u16.to_le_bytes()); // PCM
        strf_a.extend_from_slice(&2u16.to_le_bytes()); // stereo
        strf_a.extend_from_slice(&SAMPLE_RATE_HZ.to_le_bytes());
        strf_a.extend_from_slice(&audio_bytes_per_sec.to_le_bytes());
        strf_a.extend_from_slice(&4u16.to_le_bytes()); // block align
        strf_a.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
        strf_a.extend_from_slice(&0u16.to_le_bytes()); // cbSize

        let mut strl_a = Vec::new();
        write_chunk(&mut strl_a, b"strh", &strh_a);
        write_chunk(&mut strl_a, b"strf", &strf_a);
        write_list(&mut hdrl, b"strl", &strl_a);
    }

    // 4. Build `movi` + `idx1`
    let mut movi = Vec::new();
    let mut idx1 = Vec::new();
    for f in frames {
        let offset = (movi.len() + 4) as u32;
        write_chunk(&mut movi, b"00dc", &f.jpeg_bytes);
        idx1.extend_from_slice(b"00dc");
        idx1.extend_from_slice(&0x10u32.to_le_bytes()); // AVIIF_KEYFRAME
        idx1.extend_from_slice(&offset.to_le_bytes());
        idx1.extend_from_slice(&(f.jpeg_bytes.len() as u32).to_le_bytes());
    }
    if has_audio {
        let mut audio_bytes = Vec::with_capacity(pcm_stereo_i16.len() * 2);
        for &s in pcm_stereo_i16 {
            audio_bytes.extend_from_slice(&s.to_le_bytes());
        }
        let offset = (movi.len() + 4) as u32;
        write_chunk(&mut movi, b"01wb", &audio_bytes);
        idx1.extend_from_slice(b"01wb");
        idx1.extend_from_slice(&0x10u32.to_le_bytes());
        idx1.extend_from_slice(&offset.to_le_bytes());
        idx1.extend_from_slice(&(audio_bytes.len() as u32).to_le_bytes());
    }

    // 5. Wrap in RIFF AVI container
    let mut body = Vec::new();
    body.extend_from_slice(b"AVI ");
    write_list(&mut body, b"hdrl", &hdrl);
    write_list(&mut body, b"movi", &movi);
    write_chunk(&mut body, b"idx1", &idx1);

    let mut out = Vec::with_capacity(8 + body.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(&body);
    out
}

pub fn encode_pcm_wav(pcm_i16: &[i16], sample_rate: u32, channels: u16) -> Vec<u8> {
    let data_len = (pcm_i16.len() * 2) as u32;
    let byte_rate = sample_rate * channels as u32 * 2;
    let block_align = channels * 2;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for &s in pcm_i16 {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

fn write_chunk(dst: &mut Vec<u8>, tag: &[u8; 4], payload: &[u8]) {
    dst.extend_from_slice(tag);
    dst.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    dst.extend_from_slice(payload);
    if payload.len() % 2 == 1 {
        dst.push(0);
    }
}

fn write_list(dst: &mut Vec<u8>, list_type: &[u8; 4], content: &[u8]) {
    dst.extend_from_slice(b"LIST");
    dst.extend_from_slice(&((4 + content.len()) as u32).to_le_bytes());
    dst.extend_from_slice(list_type);
    dst.extend_from_slice(content);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clip_buffer_muxes_valid_avi_and_wav_with_trim() {
        let buf = ClipBuffer::new(true, 30);
        // Audio-only clip exports valid RIFF WAVE
        let tone: Vec<f32> = (0..960 * 2)
            .map(|i| (i as f32 * 0.05).sin() * 0.3)
            .collect();
        buf.push_audio_stereo_48k_at(&tone, 1_000);
        buf.push_audio_stereo_48k_at(&tone, 1_020);
        let wav = buf.export_clip(None, None).expect("wav export");
        assert_eq!(wav.mime, "audio/wav");
        assert_eq!(&wav.bytes[0..4], b"RIFF");
        assert_eq!(&wav.bytes[8..12], b"WAVE");

        // Video + audio exports valid RIFF AVI (MJPEG + PCM)
        let rgba = vec![80u8; 160 * 96 * 4];
        buf.push_video_rgba_at(&rgba, 160, 96, 1_000);
        buf.push_video_rgba_at(&rgba, 160, 96, 1_100);
        buf.push_video_rgba_at(&rgba, 160, 96, 1_200);
        let avi = buf.export_clip(Some(0), Some(150)).expect("avi export");
        assert_eq!(avi.mime, "video/x-msvideo");
        assert_eq!(&avi.bytes[0..4], b"RIFF");
        assert_eq!(&avi.bytes[8..12], b"AVI ");
        assert_eq!(avi.frame_count, 2);
        assert!(avi.has_audio);
    }
}
