use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::time::{Duration, Instant};

use chudcord_core::identity::UserId;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, StreamConfig};
use image::imageops::FilterType;
use image::RgbaImage;
use rusty_h264::{Decoder, Encoder, EncoderConfig, Preset, YuvFrame};
use rusty_opus::{Application, OpusEncoder};
use tracing::{debug, warn};
use xcap::{Monitor, Window};

use crate::{
    CaptureSourceInfo, MediaError, MediaResult, ScreenCaptureBackend, StreamAudioPacket,
    VideoPacket, VideoPreset,
};

#[derive(Debug, Clone)]
pub struct CapturedThumbnail {
    pub info: CaptureSourceInfo,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct DecodedVideoFrame {
    pub broadcaster: UserId,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub frame_index: u64,
    pub fps_estimate: f32,
    pub bitrate_kbps: u32,
}

#[derive(Debug, Clone)]
pub enum StreamOutboundPacket {
    Video(VideoPacket),
    Audio(StreamAudioPacket),
}

/// Real-time Screen & Window Share Engine:
/// - Enumerates all Monitors & Windows with thumbnails via `xcap`
/// - Encodes frames in real-time with pure-Rust `rusty_h264` (`Preset::Fast`, zero-lookahead)
/// - Optionally captures Windows WASAPI system-audio loopback via `cpal` + stereo `rusty-opus`
pub struct ScreenShareEngine {
    running: Arc<AtomicBool>,
    force_keyframe: Arc<AtomicBool>,
    worker_stop: Mutex<Option<Arc<AtomicBool>>>,
    latest_local_preview: Arc<Mutex<Option<DecodedVideoFrame>>>,
}

impl Default for ScreenShareEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl ScreenShareEngine {
    pub fn new() -> Self {
        Self {
            running: Arc::new(AtomicBool::new(false)),
            force_keyframe: Arc::new(AtomicBool::new(false)),
            worker_stop: Mutex::new(None),
            latest_local_preview: Arc::new(Mutex::new(None)),
        }
    }

    pub fn is_sharing(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }

    pub fn request_keyframe(&self) {
        self.force_keyframe.store(true, Ordering::Relaxed);
    }

    pub fn latest_local_preview(&self) -> Option<DecodedVideoFrame> {
        self.latest_local_preview
            .lock()
            .ok()
            .and_then(|g| g.clone())
    }

    /// Enumerate all Monitors and visible application Windows with downscaled RGBA thumbnails.
    pub fn list_sources_with_thumbnails() -> Vec<CapturedThumbnail> {
        let mut results = Vec::new();

        if let Ok(monitors) = Monitor::all() {
            for (idx, m) in monitors.into_iter().enumerate() {
                let id = m.id().unwrap_or(idx as u32);
                let title = m
                    .friendly_name()
                    .or_else(|_| m.name())
                    .unwrap_or_else(|_| format!("Monitor {}", idx + 1));
                let w = m.width().unwrap_or(1920);
                let h = m.height().unwrap_or(1080);
                let primary = m.is_primary().unwrap_or(false);
                let label = if primary {
                    format!("{title} (Primary)")
                } else {
                    title
                };
                let (tw, th, rgba) = match m.capture_image() {
                    Ok(img) => make_thumbnail(&img, 320, 180),
                    Err(_) => (2, 2, vec![30, 32, 42, 255].repeat(4)),
                };
                results.push(CapturedThumbnail {
                    info: CaptureSourceInfo {
                        id: format!("monitor:{id}"),
                        title: label,
                        app_name: format!("{w}×{h}"),
                        is_monitor: true,
                        width: w,
                        height: h,
                    },
                    width: tw,
                    height: th,
                    rgba,
                });
            }
        }

        if let Ok(windows) = Window::all() {
            let mut count = 0usize;
            for w in windows {
                if count >= 14 {
                    break;
                }
                if w.is_minimized().unwrap_or(true) {
                    continue;
                }
                let title = w.title().unwrap_or_default();
                let app_name = w.app_name().unwrap_or_default();
                let width = w.width().unwrap_or(0);
                let height = w.height().unwrap_or(0);
                if title.trim().is_empty() || width < 160 || height < 120 {
                    continue;
                }
                let Ok(id) = w.id() else {
                    continue;
                };
                let (tw, th, rgba) = match w.capture_image() {
                    Ok(img) => make_thumbnail(&img, 320, 180),
                    Err(_) => continue,
                };
                count += 1;
                results.push(CapturedThumbnail {
                    info: CaptureSourceInfo {
                        id: format!("window:{id}"),
                        title,
                        app_name,
                        is_monitor: false,
                        width,
                        height,
                    },
                    width: tw,
                    height: th,
                    rgba,
                });
            }
        }

        results
    }

    pub fn start_share<F>(
        &self,
        broadcaster: UserId,
        space_id: String,
        channel_id: String,
        source_id: String,
        preset: VideoPreset,
        capture_system_audio: bool,
        on_packet: F,
    ) -> MediaResult<()>
    where
        F: Fn(StreamOutboundPacket) + Send + Sync + 'static,
    {
        self.stop();

        let stop_flag = Arc::new(AtomicBool::new(false));
        if let Ok(mut guard) = self.worker_stop.lock() {
            *guard = Some(stop_flag.clone());
        }
        self.running.store(true, Ordering::Relaxed);

        let on_packet = Arc::new(on_packet);

        // Optional Windows WASAPI loopback system-audio stream.
        if capture_system_audio {
            spawn_loopback_audio_thread(
                stop_flag.clone(),
                broadcaster,
                space_id.clone(),
                channel_id.clone(),
                on_packet.clone(),
            );
        }

        // Video capture + H.264 encode thread.
        let running = self.running.clone();
        let force_kf = self.force_keyframe.clone();
        let preview_slot = self.latest_local_preview.clone();

        std::thread::Builder::new()
            .name("chudcord-screen-share".into())
            .spawn(move || {
                // Keep encode dimensions cleanly scaled & even (divisible by 16 for optimal H.264 speed).
                let target_h = ((preset.height.min(1080) / 16) * 16).max(360) as usize;
                let target_w = ((preset.width.min(1920) / 16) * 16).max(640) as usize;
                let frame_interval =
                    Duration::from_secs_f64(1.0 / (preset.fps.clamp(10, 60) as f64));

                let mut cfg = EncoderConfig::new(target_w, target_h);
                cfg.preset = Preset::Fast;
                cfg.lookahead = 0; // Zero-latency real-time streaming
                cfg.gop_size = (preset.fps * 2).max(30);
                cfg.bitrate = preset.bitrate_kbps * 1000;
                cfg.framerate = preset.fps as f32;

                let Ok(mut encoder) = Encoder::new(cfg.clone()) else {
                    warn!("failed to initialize rusty_h264 encoder");
                    running.store(false, Ordering::Relaxed);
                    return;
                };

                let mut frame_index: u64 = 0;
                let mut bytes_window: usize = 0;
                let mut frames_window: u32 = 0;
                let mut stats_since = Instant::now();
                let mut cur_fps = preset.fps as f32;
                let mut cur_kbps = preset.bitrate_kbps;

                while !stop_flag.load(Ordering::Relaxed) {
                    let loop_start = Instant::now();

                    let Some(captured) = capture_source_frame(&source_id) else {
                        std::thread::sleep(Duration::from_millis(80));
                        continue;
                    };

                    // Resize if source dimensions differ from target encode dimensions.
                    let scaled = if captured.width() as usize == target_w
                        && captured.height() as usize == target_h
                    {
                        captured
                    } else {
                        image::imageops::resize(
                            &captured,
                            target_w as u32,
                            target_h as u32,
                            FilterType::Triangle,
                        )
                    };

                    // If a new viewer joined or relay re-parented, reset encoder to emit immediate SPS/PPS+IDR.
                    let forced_idr = force_kf.swap(false, Ordering::Relaxed);
                    if forced_idr {
                        if let Ok(fresh) = Encoder::new(cfg.clone()) {
                            encoder = fresh;
                        }
                    }

                    let yuv = rgba_to_yuv420(&scaled, target_w, target_h);
                    let nal_bytes = encoder.encode(&yuv);

                    if !nal_bytes.is_empty() {
                        let is_keyframe =
                            forced_idr || frame_index % (cfg.gop_size as u64) == 0;
                        bytes_window += nal_bytes.len();
                        frames_window += 1;

                        let elapsed_stats = stats_since.elapsed();
                        if elapsed_stats >= Duration::from_secs(1) {
                            let secs = elapsed_stats.as_secs_f32().max(0.1);
                            cur_fps = frames_window as f32 / secs;
                            cur_kbps = ((bytes_window as f32 * 8.0) / (secs * 1000.0)) as u32;
                            bytes_window = 0;
                            frames_window = 0;
                            stats_since = Instant::now();
                        }

                        // Update local preview frame for broadcaster's own stage view.
                        if let Ok(mut slot) = preview_slot.lock() {
                            *slot = Some(DecodedVideoFrame {
                                broadcaster,
                                width: target_w as u32,
                                height: target_h as u32,
                                rgba: scaled.into_raw(),
                                frame_index,
                                fps_estimate: cur_fps,
                                bitrate_kbps: cur_kbps,
                            });
                        }

                        let pkt = VideoPacket {
                            space_id: space_id.clone(),
                            channel_id: channel_id.clone(),
                            broadcaster,
                            width: target_w as u32,
                            height: target_h as u32,
                            fps: preset.fps,
                            frame_index,
                            is_keyframe,
                            nal_payload: nal_bytes,
                        };
                        on_packet(StreamOutboundPacket::Video(pkt));
                        frame_index = frame_index.wrapping_add(1);
                    }

                    let spent = loop_start.elapsed();
                    if spent < frame_interval {
                        std::thread::sleep(frame_interval - spent);
                    }
                }

                if let Ok(mut slot) = preview_slot.lock() {
                    *slot = None;
                }
                running.store(false, Ordering::Relaxed);
                debug!("ChudCord screen share stopped");
            })
            .map_err(|e| MediaError::ScreenCapture(e.to_string()))?;

        Ok(())
    }

    pub fn stop(&self) {
        if let Ok(mut guard) = self.worker_stop.lock() {
            if let Some(flag) = guard.take() {
                flag.store(true, Ordering::Relaxed);
            }
        }
        self.running.store(false, Ordering::Relaxed);
        if let Ok(mut slot) = self.latest_local_preview.lock() {
            *slot = None;
        }
    }
}

impl Drop for ScreenShareEngine {
    fn drop(&mut self) {
        self.stop();
    }
}

impl ScreenCaptureBackend for ScreenShareEngine {
    fn list_sources(&self) -> MediaResult<Vec<CaptureSourceInfo>> {
        Ok(Self::list_sources_with_thumbnails()
            .into_iter()
            .map(|t| t.info)
            .collect())
    }
}

/// Stateful H.264 viewer decoder converting incoming `VideoPacket` NAL units into RGBA frames.
pub struct H264VideoDecoder {
    decoder: Decoder,
    bytes_window: usize,
    frames_window: u32,
    stats_since: Instant,
    fps_estimate: f32,
    bitrate_kbps: u32,
}

impl Default for H264VideoDecoder {
    fn default() -> Self {
        Self::new()
    }
}

impl H264VideoDecoder {
    pub fn new() -> Self {
        Self {
            decoder: Decoder::new(),
            bytes_window: 0,
            frames_window: 0,
            stats_since: Instant::now(),
            fps_estimate: 0.0,
            bitrate_kbps: 0,
        }
    }

    pub fn decode_packet(&mut self, packet: &VideoPacket) -> Option<DecodedVideoFrame> {
        self.bytes_window += packet.nal_payload.len();
        let yuv = self.decoder.decode(&packet.nal_payload).ok()??;
        self.frames_window += 1;

        let elapsed = self.stats_since.elapsed();
        if elapsed >= Duration::from_secs(1) {
            let secs = elapsed.as_secs_f32().max(0.1);
            self.fps_estimate = self.frames_window as f32 / secs;
            self.bitrate_kbps = ((self.bytes_window as f32 * 8.0) / (secs * 1000.0)) as u32;
            self.bytes_window = 0;
            self.frames_window = 0;
            self.stats_since = Instant::now();
        }

        let rgba = yuv420_to_rgba(&yuv);
        Some(DecodedVideoFrame {
            broadcaster: packet.broadcaster,
            width: yuv.width as u32,
            height: yuv.height as u32,
            rgba,
            frame_index: packet.frame_index,
            fps_estimate: self.fps_estimate,
            bitrate_kbps: self.bitrate_kbps,
        })
    }
}

fn spawn_loopback_audio_thread(
    stop: Arc<AtomicBool>,
    broadcaster: UserId,
    space_id: String,
    channel_id: String,
    on_packet: Arc<dyn Fn(StreamOutboundPacket) + Send + Sync>,
) {
    let _ = std::thread::Builder::new()
        .name("chudcord-wasapi-loopback".into())
        .spawn(move || {
            let host = cpal::default_host();
            let Some(out_dev) = host.default_output_device() else {
                return;
            };
            let Ok(supported) = out_dev.default_output_config() else {
                return;
            };
            let cfg: StreamConfig = supported.clone().into();
            let ch = cfg.channels as usize;
            let rate = cfg.sample_rate;
            let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<f32>>(64);

            // In CPAL on Windows, building an input stream on an output device captures WASAPI loopback!
            let stream_res = match supported.sample_format() {
                SampleFormat::F32 => out_dev.build_input_stream(
                    cfg,
                    move |data: &[f32], _| {
                        let stereo = to_stereo_48k(data, ch, rate);
                        let _ = tx.try_send(stereo);
                    },
                    |e| warn!(error = %e, "WASAPI loopback stream error"),
                    None,
                ),
                _ => return,
            };
            let Ok(stream) = stream_res else {
                debug!("WASAPI loopback capture not supported on current device");
                return;
            };
            let _ = stream.play();

            let Ok(mut encoder) = OpusEncoder::new(48_000, 2, Application::Audio) else {
                return;
            };
            encoder.bitrate_bps = 96_000;
            let mut accum: Vec<f32> = Vec::with_capacity(960 * 2 * 4);
            let mut opus_buf = [0u8; 1500];
            let mut seq = 0u32;

            while !stop.load(Ordering::Relaxed) {
                match rx.recv_timeout(Duration::from_millis(40)) {
                    Ok(chunk) => {
                        accum.extend_from_slice(&chunk);
                        while accum.len() >= 960 * 2 {
                            let frame: Vec<f32> = accum.drain(..960 * 2).collect();
                            if let Ok(len) = encoder.encode(&frame, 960, &mut opus_buf) {
                                seq = seq.wrapping_add(1);
                                on_packet(StreamOutboundPacket::Audio(StreamAudioPacket {
                                    space_id: space_id.clone(),
                                    channel_id: channel_id.clone(),
                                    broadcaster,
                                    sequence: seq,
                                    opus_payload: opus_buf[..len].to_vec(),
                                }));
                            }
                        }
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }
            drop(stream);
        });
}

fn capture_source_frame(source_id: &str) -> Option<RgbaImage> {
    if let Some(mon_id_str) = source_id.strip_prefix("monitor:") {
        let target_id: u32 = mon_id_str.parse().ok()?;
        let monitors = Monitor::all().ok()?;
        let mon = monitors
            .into_iter()
            .find(|m| m.id().ok() == Some(target_id))?;
        mon.capture_image().ok()
    } else if let Some(win_id_str) = source_id.strip_prefix("window:") {
        let target_id: u32 = win_id_str.parse().ok()?;
        let windows = Window::all().ok()?;
        let win = windows
            .into_iter()
            .find(|w| w.id().ok() == Some(target_id))?;
        win.capture_image().ok()
    } else {
        Monitor::all().ok()?.into_iter().next()?.capture_image().ok()
    }
}

fn make_thumbnail(img: &RgbaImage, max_w: u32, max_h: u32) -> (u32, u32, Vec<u8>) {
    let resized = image::imageops::resize(img, max_w, max_h, FilterType::Nearest);
    let (w, h) = resized.dimensions();
    (w, h, resized.into_raw())
}

fn to_stereo_48k(input: &[f32], channels: usize, in_rate: u32) -> Vec<f32> {
    let ch = channels.max(1);
    let frames = input.len() / ch;
    let mut stereo = Vec::with_capacity(frames * 2);
    for f in 0..frames {
        let l = input[f * ch];
        let r = if ch >= 2 { input[f * ch + 1] } else { l };
        stereo.push(l);
        stereo.push(r);
    }
    if in_rate == 48_000 || frames < 2 {
        return stereo;
    }
    let ratio = 48_000.0 / in_rate as f64;
    let out_frames = ((frames as f64) * ratio).round() as usize;
    let mut out = Vec::with_capacity(out_frames * 2);
    for i in 0..out_frames {
        let pos = i as f64 / ratio;
        let idx = (pos.floor() as usize).min(frames - 1);
        let next = (idx + 1).min(frames - 1);
        let t = (pos - idx as f64) as f32;
        let l = stereo[idx * 2] + (stereo[next * 2] - stereo[idx * 2]) * t;
        let r = stereo[idx * 2 + 1] + (stereo[next * 2 + 1] - stereo[idx * 2 + 1]) * t;
        out.push(l);
        out.push(r);
    }
    out
}

/// Fast BT.601 RGBA -> Planar YUV420 conversion for H.264 encoding.
pub fn rgba_to_yuv420(img: &RgbaImage, width: usize, height: usize) -> YuvFrame {
    let raw = img.as_raw();
    let cw = width / 2;
    let ch = height / 2;
    let mut y = vec![0u8; width * height];
    let mut u = vec![0u8; cw * ch];
    let mut v = vec![0u8; cw * ch];

    for j in 0..height {
        let row_off = j * width;
        for i in 0..width {
            let p = (row_off + i) * 4;
            let r = raw[p] as i32;
            let g = raw[p + 1] as i32;
            let b = raw[p + 2] as i32;
            let yv = ((66 * r + 129 * g + 25 * b + 128) >> 8) + 16;
            y[row_off + i] = yv.clamp(0, 255) as u8;
        }
    }

    for j in 0..ch {
        for i in 0..cw {
            let mut r_sum = 0i32;
            let mut g_sum = 0i32;
            let mut b_sum = 0i32;
            for dj in 0..2 {
                for di in 0..2 {
                    let p = ((j * 2 + dj) * width + (i * 2 + di)) * 4;
                    r_sum += raw[p] as i32;
                    g_sum += raw[p + 1] as i32;
                    b_sum += raw[p + 2] as i32;
                }
            }
            let r = r_sum >> 2;
            let g = g_sum >> 2;
            let b = b_sum >> 2;
            let uv = ((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128;
            let vv = ((112 * r - 94 * g - 18 * b + 128) >> 8) + 128;
            let idx = j * cw + i;
            u[idx] = uv.clamp(0, 255) as u8;
            v[idx] = vv.clamp(0, 255) as u8;
        }
    }

    YuvFrame {
        width,
        height,
        y,
        u,
        v,
    }
}

/// Fast BT.601 Planar YUV420 -> RGBA conversion for GPU texture display in `iced`.
pub fn yuv420_to_rgba(frame: &YuvFrame) -> Vec<u8> {
    let w = frame.width;
    let h = frame.height;
    let cw = w / 2;
    let mut rgba = vec![255u8; w * h * 4];

    for j in 0..h {
        let y_row = j * w;
        let c_row = (j / 2) * cw;
        for i in 0..w {
            let c = frame.y[y_row + i] as i32 - 16;
            let d = frame.u[c_row + (i / 2)] as i32 - 128;
            let e = frame.v[c_row + (i / 2)] as i32 - 128;

            let r = (298 * c + 409 * e + 128) >> 8;
            let g = (298 * c - 100 * d - 208 * e + 128) >> 8;
            let b = (298 * c + 516 * d + 128) >> 8;

            let p = (y_row + i) * 4;
            rgba[p] = r.clamp(0, 255) as u8;
            rgba[p + 1] = g.clamp(0, 255) as u8;
            rgba[p + 2] = b.clamp(0, 255) as u8;
            rgba[p + 3] = 255;
        }
    }

    rgba
}

#[cfg(test)]
mod tests {
    use super::*;
    use chudcord_core::identity::LocalIdentity;

    #[test]
    fn h264_rgba_encode_decode_roundtrip() {
        let w = 128usize;
        let h = 96usize;
        let mut img = RgbaImage::new(w as u32, h as u32);
        for (x, y, px) in img.enumerate_pixels_mut() {
            *px = image::Rgba([(x * 2) as u8, (y * 2) as u8, 180, 255]);
        }

        let mut cfg = EncoderConfig::new(w, h);
        cfg.preset = Preset::Fast;
        cfg.lookahead = 0;
        cfg.gop_size = 30;
        let mut enc = Encoder::new(cfg).unwrap();

        let yuv = rgba_to_yuv420(&img, w, h);
        let nal = enc.encode(&yuv);
        assert!(!nal.is_empty());

        let mut dec = H264VideoDecoder::new();
        let pkt = VideoPacket {
            space_id: "sp".into(),
            channel_id: "vc".into(),
            broadcaster: LocalIdentity::generate("Test").user_id(),
            width: w as u32,
            height: h as u32,
            fps: 30,
            frame_index: 0,
            is_keyframe: true,
            nal_payload: nal,
        };
        let frame = dec.decode_packet(&pkt).expect("decoded frame");
        assert_eq!(frame.width, w as u32);
        assert_eq!(frame.height, h as u32);
        assert_eq!(frame.rgba.len(), w * h * 4);
    }
}
