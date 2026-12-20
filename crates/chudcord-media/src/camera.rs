use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::time::{Duration, Instant};

use chudcord_core::identity::UserId;
use fast_image_resize::Resizer;
use nokhwa::pixel_format::RgbFormat;
use nokhwa::utils::{ApiBackend, CameraIndex, RequestedFormat, RequestedFormatType};
use nokhwa::Camera;
use serde::{Deserialize, Serialize};
use tracing::{debug, warn};

use crate::screen::{simd_resize_rgba, TileDeltaEncoder};
use crate::{MediaError, MediaResult, VideoPacket};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CameraDeviceInfo {
    pub index: u32,
    pub name: String,
    pub description: String,
}

#[derive(Debug, Clone)]
pub enum VideoBackgroundMode {
    None,
    Blur,
    Preset(String),
    CustomImage {
        width: u32,
        height: u32,
        rgba: Arc<Vec<u8>>,
    },
}

impl Default for VideoBackgroundMode {
    fn default() -> Self {
        Self::None
    }
}

/// Real-time webcam capture engine powered by `nokhwa` (MSMF on Windows) with live
/// swappable custom video backgrounds (none, blur, studio presets, custom images).
pub struct WebcamEngine {
    running: Arc<AtomicBool>,
    force_keyframe: Arc<AtomicBool>,
    background: Arc<Mutex<VideoBackgroundMode>>,
    worker_stop: Mutex<Option<Arc<AtomicBool>>>,
    last_error: Arc<Mutex<Option<String>>>,
}

impl Default for WebcamEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl WebcamEngine {
    pub fn new() -> Self {
        Self {
            running: Arc::new(AtomicBool::new(false)),
            force_keyframe: Arc::new(AtomicBool::new(false)),
            background: Arc::new(Mutex::new(VideoBackgroundMode::None)),
            worker_stop: Mutex::new(None),
            last_error: Arc::new(Mutex::new(None)),
        }
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }

    pub fn request_keyframe(&self) {
        self.force_keyframe.store(true, Ordering::Relaxed);
    }

    pub fn last_error(&self) -> Option<String> {
        self.last_error.lock().ok().and_then(|g| g.clone())
    }

    pub fn set_background(&self, mode: VideoBackgroundMode) {
        if let Ok(mut guard) = self.background.lock() {
            *guard = mode;
        }
        self.force_keyframe.store(true, Ordering::Relaxed);
    }

    pub fn list_cameras() -> Vec<CameraDeviceInfo> {
        match nokhwa::query(ApiBackend::Auto) {
            Ok(list) => list
                .into_iter()
                .enumerate()
                .map(|(fallback_idx, info)| {
                    let index = match info.index() {
                        CameraIndex::Index(i) => *i,
                        CameraIndex::String(_) => fallback_idx as u32,
                    };
                    CameraDeviceInfo {
                        index,
                        name: info.human_name().to_string(),
                        description: info.description().to_string(),
                    }
                })
                .collect(),
            Err(e) => {
                debug!(error = %e, "no camera backend available");
                Vec::new()
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn start<F>(
        &self,
        camera_index: u32,
        bg: VideoBackgroundMode,
        target_w: u32,
        target_h: u32,
        broadcaster: UserId,
        space_id: String,
        channel_id: String,
        on_packet: F,
    ) -> MediaResult<()>
    where
        F: Fn(VideoPacket, f32, u32) + Send + Sync + 'static,
    {
        self.stop();
        self.set_background(bg);
        if let Ok(mut err) = self.last_error.lock() {
            *err = None;
        }

        let stop_flag = Arc::new(AtomicBool::new(false));
        if let Ok(mut guard) = self.worker_stop.lock() {
            *guard = Some(stop_flag.clone());
        }
        self.running.store(true, Ordering::Relaxed);
        self.force_keyframe.store(true, Ordering::Relaxed);

        let running = self.running.clone();
        let force_kf = self.force_keyframe.clone();
        let bg_slot = self.background.clone();
        let err_slot = self.last_error.clone();
        let (init_tx, init_rx) = std::sync::mpsc::sync_channel::<Result<(), String>>(1);

        std::thread::Builder::new()
            .name("chudcord-webcam".into())
            .spawn(move || {
                let requested = RequestedFormat::new::<RgbFormat>(
                    RequestedFormatType::AbsoluteHighestFrameRate,
                );
                let mut camera = match Camera::new(CameraIndex::Index(camera_index), requested) {
                    Ok(c) => c,
                    Err(e) => {
                        let msg = format!("Camera unavailable: {e}");
                        warn!("{msg}");
                        if let Ok(mut g) = err_slot.lock() {
                            *g = Some(msg.clone());
                        }
                        let _ = init_tx.send(Err(msg));
                        running.store(false, Ordering::Relaxed);
                        return;
                    }
                };
                if let Err(e) = camera.open_stream() {
                    let msg = format!("Failed to open camera stream: {e}");
                    warn!("{msg}");
                    if let Ok(mut g) = err_slot.lock() {
                        *g = Some(msg.clone());
                    }
                    let _ = init_tx.send(Err(msg));
                    running.store(false, Ordering::Relaxed);
                    return;
                }
                let _ = init_tx.send(Ok(()));

                let tw = ((target_w.clamp(320, 1280) / 16) * 16).max(320);
                let th = ((target_h.clamp(180, 720) / 16) * 16).max(192);
                let mut encoder = TileDeltaEncoder::new(tw, th, 30, 3_500);
                let mut resizer = Resizer::new();
                let mut cached_bg_rgba: Option<(String, Vec<u8>)> = None;
                let interval = Duration::from_millis(33);

                while !stop_flag.load(Ordering::Relaxed) {
                    let t0 = Instant::now();
                    match camera.frame() {
                        Ok(frame) => {
                            if let Ok(rgb_img) = frame.decode_image::<RgbFormat>() {
                                let fw = rgb_img.width();
                                let fh = rgb_img.height();
                                let raw_rgb = rgb_img.into_raw();
                                let mut rgba = Vec::with_capacity((fw * fh * 4) as usize);
                                for px in raw_rgb.chunks_exact(3) {
                                    rgba.push(px[0]);
                                    rgba.push(px[1]);
                                    rgba.push(px[2]);
                                    rgba.push(255);
                                }
                                let (_, _, mut scaled) =
                                    simd_resize_rgba(&rgba, fw, fh, tw, th, &mut resizer);

                                let mode = bg_slot
                                    .lock()
                                    .map(|g| g.clone())
                                    .unwrap_or(VideoBackgroundMode::None);
                                apply_video_background_cached(
                                    &mut scaled,
                                    tw,
                                    th,
                                    &mode,
                                    &mut cached_bg_rgba,
                                    &mut resizer,
                                );

                                let forced = force_kf.swap(false, Ordering::Relaxed);
                                if let Some((is_kf, tiles, idx, fps_est, kbps_est)) =
                                    encoder.encode_frame(&scaled, forced)
                                {
                                    let pkt = VideoPacket {
                                        space_id: space_id.clone(),
                                        channel_id: channel_id.clone(),
                                        broadcaster,
                                        width: tw,
                                        height: th,
                                        fps: 30,
                                        frame_index: idx,
                                        is_keyframe: is_kf,
                                        tiles,
                                        is_webcam: true,
                                    };
                                    on_packet(pkt, fps_est, kbps_est);
                                }
                            }
                        }
                        Err(e) => {
                            debug!(error = %e, "webcam frame capture error");
                            std::thread::sleep(Duration::from_millis(25));
                        }
                    }
                    let elapsed = t0.elapsed();
                    if elapsed < interval {
                        std::thread::sleep(interval - elapsed);
                    }
                }
                let _ = camera.stop_stream();
                running.store(false, Ordering::Relaxed);
            })
            .map_err(|e| MediaError::Camera(e.to_string()))?;

        match init_rx.recv_timeout(Duration::from_secs(4)) {
            Ok(Ok(())) => Ok(()),
            Ok(Err(msg)) => Err(MediaError::Camera(msg)),
            Err(_) => Ok(()),
        }
    }

    pub fn stop(&self) {
        if let Ok(mut guard) = self.worker_stop.lock() {
            if let Some(flag) = guard.take() {
                flag.store(true, Ordering::Relaxed);
            }
        }
        self.running.store(false, Ordering::Relaxed);
    }
}

impl Drop for WebcamEngine {
    fn drop(&mut self) {
        self.stop();
    }
}

fn apply_video_background_cached(
    rgba: &mut [u8],
    w: u32,
    h: u32,
    mode: &VideoBackgroundMode,
    cache: &mut Option<(String, Vec<u8>)>,
    resizer: &mut Resizer,
) {
    match mode {
        VideoBackgroundMode::None => {}
        VideoBackgroundMode::Blur => {
            apply_video_background(rgba, w, h, mode);
        }
        VideoBackgroundMode::Preset(id) => {
            let key = format!("preset:{id}:{w}x{h}");
            if cache.as_ref().map(|(k, _)| k.as_str()) != Some(key.as_str()) {
                *cache = Some((key, render_preset_backdrop(id, w, h)));
            }
            if let Some((_, ref bg)) = *cache {
                blend_foreground_over_bg(rgba, bg, w, h);
            }
        }
        VideoBackgroundMode::CustomImage {
            width,
            height,
            rgba: src,
        } => {
            let key = format!("custom:{width}x{height}:{}:{w}x{h}", src.len());
            if cache.as_ref().map(|(k, _)| k.as_str()) != Some(key.as_str()) {
                let (_, _, scaled) = simd_resize_rgba(src, *width, *height, w, h, resizer);
                *cache = Some((key, scaled));
            }
            if let Some((_, ref bg)) = *cache {
                blend_foreground_over_bg(rgba, bg, w, h);
            }
        }
    }
}

/// Apply a custom video background (blur, preset backdrop, or custom image) to an RGBA frame.
pub fn apply_video_background(rgba: &mut [u8], w: u32, h: u32, mode: &VideoBackgroundMode) {
    if rgba.len() < (w as usize) * (h as usize) * 4 {
        return;
    }
    match mode {
        VideoBackgroundMode::None => {}
        VideoBackgroundMode::Blur => {
            let blurred = fast_box_blur_rgba(rgba, w as usize, h as usize, 6);
            blend_foreground_over_bg(rgba, &blurred, w, h);
        }
        VideoBackgroundMode::Preset(id) => {
            let bg = render_preset_backdrop(id, w, h);
            blend_foreground_over_bg(rgba, &bg, w, h);
        }
        VideoBackgroundMode::CustomImage {
            width,
            height,
            rgba: src,
        } => {
            let mut resizer = Resizer::new();
            let (_, _, bg) = simd_resize_rgba(src, *width, *height, w, h, &mut resizer);
            blend_foreground_over_bg(rgba, &bg, w, h);
        }
    }
}

/// Fast separable box blur (downsampled 2x for 4x speed on webcam backgrounds).
fn fast_box_blur_rgba(src: &[u8], w: usize, h: usize, radius: usize) -> Vec<u8> {
    let mut tmp = vec![0u8; w * h * 4];
    let mut dst = vec![0u8; w * h * 4];
    let r = radius.max(1);
    let win = (r * 2 + 1) as u32;

    // Horizontal pass
    for y in 0..h {
        let row = y * w;
        let mut sr = 0u32;
        let mut sg = 0u32;
        let mut sb = 0u32;
        for dx in -(r as isize)..=(r as isize) {
            let cx = dx.clamp(0, (w - 1) as isize) as usize;
            let p = (row + cx) * 4;
            sr += src[p] as u32;
            sg += src[p + 1] as u32;
            sb += src[p + 2] as u32;
        }
        for x in 0..w {
            let p = (row + x) * 4;
            tmp[p] = (sr / win) as u8;
            tmp[p + 1] = (sg / win) as u8;
            tmp[p + 2] = (sb / win) as u8;
            tmp[p + 3] = 255;

            let left = (x as isize - r as isize).max(0) as usize;
            let right = (x + r + 1).min(w - 1);
            let pl = (row + left) * 4;
            let pr = (row + right) * 4;
            sr = sr + src[pr] as u32 - src[pl] as u32;
            sg = sg + src[pr + 1] as u32 - src[pl + 1] as u32;
            sb = sb + src[pr + 2] as u32 - src[pl + 2] as u32;
        }
    }

    // Vertical pass
    for x in 0..w {
        let mut sr = 0u32;
        let mut sg = 0u32;
        let mut sb = 0u32;
        for dy in -(r as isize)..=(r as isize) {
            let cy = dy.clamp(0, (h - 1) as isize) as usize;
            let p = (cy * w + x) * 4;
            sr += tmp[p] as u32;
            sg += tmp[p + 1] as u32;
            sb += tmp[p + 2] as u32;
        }
        for y in 0..h {
            let p = (y * w + x) * 4;
            dst[p] = (sr / win) as u8;
            dst[p + 1] = (sg / win) as u8;
            dst[p + 2] = (sb / win) as u8;
            dst[p + 3] = 255;

            let top = (y as isize - r as isize).max(0) as usize;
            let bot = (y + r + 1).min(h - 1);
            let pt = (top * w + x) * 4;
            let pb = (bot * w + x) * 4;
            sr = sr + tmp[pb] as u32 - tmp[pt] as u32;
            sg = sg + tmp[pb + 1] as u32 - tmp[pt + 1] as u32;
            sb = sb + tmp[pb + 2] as u32 - tmp[pt + 2] as u32;
        }
    }
    dst
}

fn render_preset_backdrop(preset: &str, w: u32, h: u32) -> Vec<u8> {
    let mut out = vec![0u8; (w * h * 4) as usize];
    let wf = w.max(1) as f32;
    let hf = h.max(1) as f32;

    let (c1, c2, grid) = match preset {
        "aurora" | "gradient-aurora" => ([26.0f32, 34.0, 96.0], [16.0, 148.0, 136.0], false),
        "sunset" => ([76.0, 29.0, 118.0], [234.0, 88.0, 12.0], false),
        "cyber" | "cyber-grid" => ([15.0, 16.0, 38.0], [88.0, 28.0, 135.0], true),
        "cozy" | "cozy-desk" => ([44.0, 33.0, 28.0], [84.0, 58.0, 42.0], false),
        "midnight" | "midnight-blur" => ([12.0, 16.0, 34.0], [30.0, 41.0, 79.0], false),
        _ => ([22.0, 23.0, 30.0], [42.0, 46.0, 62.0], false), // studio-dark
    };

    for y in 0..h as usize {
        let vy = y as f32 / hf;
        for x in 0..w as usize {
            let vx = x as f32 / wf;
            let t = (vx * 0.55 + vy * 0.45).clamp(0.0, 1.0);
            let mut r = c1[0] + (c2[0] - c1[0]) * t;
            let mut g = c1[1] + (c2[1] - c1[1]) * t;
            let mut b = c1[2] + (c2[2] - c1[2]) * t;
            if grid && (x % 32 == 0 || y % 32 == 0) {
                r = (r + 22.0).min(255.0);
                g = (g + 48.0).min(255.0);
                b = (b + 72.0).min(255.0);
            }
            let glow = (1.0 - ((vx - 0.5).powi(2) + (vy - 0.35).powi(2)).sqrt() * 1.4).max(0.0);
            let p = (y * w as usize + x) * 4;
            out[p] = (r + glow * 18.0).min(255.0) as u8;
            out[p + 1] = (g + glow * 18.0).min(255.0) as u8;
            out[p + 2] = (b + glow * 26.0).min(255.0) as u8;
            out[p + 3] = 255;
        }
    }
    out
}

/// Center-weighted elliptical head-and-shoulders matte with subtle skin-tone edge preservation.
fn blend_foreground_over_bg(fg: &mut [u8], bg: &[u8], w: u32, h: u32) {
    let wu = w as usize;
    let hu = h as usize;
    let wf = w.max(1) as f32;
    let hf = h.max(1) as f32;

    for y in 0..hu {
        let ny = y as f32 / hf;
        // Shoulders widen smoothly toward the bottom of the frame.
        let half_w = 0.23 + (ny.max(0.32) - 0.32) * 0.38;
        for x in 0..wu {
            let nx = x as f32 / wf;
            let dx = (nx - 0.5) / half_w.max(0.18);
            let dy = (ny - 0.62) / 0.52;
            let dist = (dx * dx + dy * dy).sqrt();

            let p = (y * wu + x) * 4;
            let r = fg[p] as f32;
            let g = fg[p + 1] as f32;
            let b = fg[p + 2] as f32;

            // Gentle skin-tone boost near the ellipse edge so face/hands don't blur out.
            let is_skin = r > 80.0 && g > 40.0 && b > 20.0 && r > g && r > b && (r - g) > 12.0;
            let adj_dist = if is_skin && dist < 1.2 {
                dist - 0.14
            } else {
                dist
            };

            let alpha = if adj_dist <= 0.80 {
                1.0
            } else if adj_dist >= 1.05 {
                0.0
            } else {
                let t = (adj_dist - 0.80) / 0.25;
                1.0 - t * t * (3.0 - 2.0 * t)
            };

            if alpha < 0.999 {
                let inv = 1.0 - alpha;
                fg[p] = (r * alpha + bg[p] as f32 * inv) as u8;
                fg[p + 1] = (g * alpha + bg[p + 1] as f32 * inv) as u8;
                fg[p + 2] = (b * alpha + bg[p + 2] as f32 * inv) as u8;
            }
            fg[p + 3] = 255;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn video_background_blur_and_preset_apply_cleanly() {
        let w = 160u32;
        let h = 90u32;
        let mut frame = vec![0u8; (w * h * 4) as usize];
        for y in 0..h as usize {
            for x in 0..w as usize {
                let p = (y * w as usize + x) * 4;
                frame[p] = if (x + y) % 8 < 4 { 240 } else { 20 };
                frame[p + 1] = 100;
                frame[p + 2] = 180;
                frame[p + 3] = 255;
            }
        }
        let original = frame.clone();
        apply_video_background(&mut frame, w, h, &VideoBackgroundMode::Blur);
        // Corner pixel should be blurred (changed), center foreground preserved.
        assert_ne!(frame[0], original[0]);
        let center_p = ((h / 2) * w + w / 2) as usize * 4;
        assert_eq!(frame[center_p], original[center_p]);

        let mut preset_frame = original.clone();
        apply_video_background(
            &mut preset_frame,
            w,
            h,
            &VideoBackgroundMode::Preset("aurora".into()),
        );
        assert_ne!(preset_frame[0], original[0]);
        assert_eq!(preset_frame[center_p], original[center_p]);
    }
}
