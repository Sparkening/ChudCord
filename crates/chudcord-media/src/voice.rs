use std::collections::{HashMap, VecDeque};
use std::sync::{
    atomic::{AtomicBool, AtomicU32, Ordering},
    Arc, Mutex,
};
use std::time::{Duration, Instant};

use chudcord_core::identity::UserId;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, StreamConfig};
use nnnoiseless::DenoiseState;
use rusty_opus::{Application, OpusDecoder, OpusEncoder};
use tracing::{debug, warn};

use crate::{AudioBackend, AudioDeviceInfo, MediaError, MediaResult, VoicePacket};

pub const VOICE_SAMPLE_RATE: u32 = 48_000;
pub const VOICE_FRAME_SAMPLES: usize = 960; // 20 ms at 48 kHz mono
pub const RNNOISE_FRAME_SAMPLES: usize = DenoiseState::FRAME_SIZE; // 480 samples (10 ms)

#[derive(Debug, Clone)]
pub struct VoiceSettingsSnapshot {
    pub input_device: Option<String>,
    pub output_device: Option<String>,
    pub input_volume: f32,
    pub output_volume: f32,
    pub stream_volume: f32,
    pub vad_threshold_db: f32,
    pub push_to_talk: bool,
    pub rnnoise_enabled: bool,
}

impl Default for VoiceSettingsSnapshot {
    fn default() -> Self {
        Self {
            input_device: None,
            output_device: None,
            input_volume: 1.0,
            output_volume: 1.0,
            stream_volume: 0.85,
            vad_threshold_db: -45.0,
            push_to_talk: false,
            rnnoise_enabled: true,
        }
    }
}

struct PeerAudioChannel {
    decoder: OpusDecoder,
    pcm_queue: VecDeque<f32>,
    gain: f32,
    muted: bool,
    last_spoke: Instant,
    speaking: bool,
}

impl PeerAudioChannel {
    fn new() -> MediaResult<Self> {
        let decoder = OpusDecoder::new(VOICE_SAMPLE_RATE as i32, 1)
            .map_err(|e| MediaError::Codec(format!("opus decoder init: {e:?}")))?;
        Ok(Self {
            decoder,
            pcm_queue: VecDeque::with_capacity(VOICE_FRAME_SAMPLES * 8),
            gain: 1.0,
            muted: false,
            last_spoke: Instant::now() - Duration::from_secs(10),
            speaking: false,
        })
    }
}

struct StreamAudioChannel {
    decoder: OpusDecoder,
    pcm_queue: VecDeque<f32>, // interleaved stereo 48kHz
}

impl StreamAudioChannel {
    fn new() -> MediaResult<Self> {
        let decoder = OpusDecoder::new(VOICE_SAMPLE_RATE as i32, 2)
            .map_err(|e| MediaError::Codec(format!("stream opus decoder init: {e:?}")))?;
        Ok(Self {
            decoder,
            pcm_queue: VecDeque::with_capacity(VOICE_FRAME_SAMPLES * 2 * 8),
        })
    }
}

struct SharedVoiceState {
    settings: VoiceSettingsSnapshot,
    peers: HashMap<UserId, PeerAudioChannel>,
    stream_audio: Option<StreamAudioChannel>,
    mic_test_queue: VecDeque<f32>,
    peer_volumes: HashMap<UserId, f32>,
    peer_muted: HashMap<UserId, bool>,
}

/// Real-time P2P Voice Engine powered by `cpal` (WASAPI/CoreAudio/PipeWire),
/// `nnnoiseless` (pure-Rust RNNoise), and `rusty-opus` (pure-Rust RFC 6716 Opus).
pub struct VoiceEngine {
    shared: Arc<Mutex<SharedVoiceState>>,
    muted: Arc<AtomicBool>,
    deafened: Arc<AtomicBool>,
    ptt_pressed: Arc<AtomicBool>,
    mic_test_enabled: Arc<AtomicBool>,
    self_speaking: Arc<AtomicBool>,
    /// Encoded f32 bits of current mic input RMS level in dBFS (-90.0..0.0).
    mic_level_db_bits: Arc<AtomicU32>,
    running: Arc<AtomicBool>,
    worker_stop: Mutex<Option<Arc<AtomicBool>>>,
}

impl Default for VoiceEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl VoiceEngine {
    pub fn new() -> Self {
        Self {
            shared: Arc::new(Mutex::new(SharedVoiceState {
                settings: VoiceSettingsSnapshot::default(),
                peers: HashMap::new(),
                stream_audio: StreamAudioChannel::new().ok(),
                mic_test_queue: VecDeque::with_capacity(VOICE_FRAME_SAMPLES * 8),
                peer_volumes: HashMap::new(),
                peer_muted: HashMap::new(),
            })),
            muted: Arc::new(AtomicBool::new(false)),
            deafened: Arc::new(AtomicBool::new(false)),
            ptt_pressed: Arc::new(AtomicBool::new(false)),
            mic_test_enabled: Arc::new(AtomicBool::new(false)),
            self_speaking: Arc::new(AtomicBool::new(false)),
            mic_level_db_bits: Arc::new(AtomicU32::new((-90.0_f32).to_bits())),
            running: Arc::new(AtomicBool::new(false)),
            worker_stop: Mutex::new(None),
        }
    }

    pub fn list_input_devices_static() -> Vec<AudioDeviceInfo> {
        let host = cpal::default_host();
        let default_name = host
            .default_input_device()
            .and_then(|d| d.description().ok().map(|desc| desc.name().to_string()));
        let mut out = Vec::new();
        if let Ok(devs) = host.input_devices() {
            for (idx, dev) in devs.enumerate() {
                if let Ok(desc) = dev.description() {
                    let name = desc.name().to_string();
                    let is_default = default_name.as_deref() == Some(name.as_str());
                    out.push(AudioDeviceInfo {
                        id: format!("in-{idx}-{name}"),
                        name,
                        is_default,
                    });
                }
            }
        }
        if out.is_empty() {
            out.push(AudioDeviceInfo {
                id: "default-in".into(),
                name: "System Default Microphone".into(),
                is_default: true,
            });
        }
        out
    }

    pub fn list_output_devices_static() -> Vec<AudioDeviceInfo> {
        let host = cpal::default_host();
        let default_name = host
            .default_output_device()
            .and_then(|d| d.description().ok().map(|desc| desc.name().to_string()));
        let mut out = Vec::new();
        if let Ok(devs) = host.output_devices() {
            for (idx, dev) in devs.enumerate() {
                if let Ok(desc) = dev.description() {
                    let name = desc.name().to_string();
                    let is_default = default_name.as_deref() == Some(name.as_str());
                    out.push(AudioDeviceInfo {
                        id: format!("out-{idx}-{name}"),
                        name,
                        is_default,
                    });
                }
            }
        }
        if out.is_empty() {
            out.push(AudioDeviceInfo {
                id: "default-out".into(),
                name: "System Default Output".into(),
                is_default: true,
            });
        }
        out
    }

    pub fn update_settings(&self, settings: VoiceSettingsSnapshot) {
        if let Ok(mut s) = self.shared.lock() {
            s.settings = settings;
        }
    }

    pub fn set_muted(&self, muted: bool) {
        self.muted.store(muted, Ordering::Relaxed);
        if muted {
            self.self_speaking.store(false, Ordering::Relaxed);
        }
    }

    pub fn set_deafened(&self, deafened: bool) {
        self.deafened.store(deafened, Ordering::Relaxed);
    }

    pub fn set_ptt_pressed(&self, pressed: bool) {
        self.ptt_pressed.store(pressed, Ordering::Relaxed);
    }

    pub fn set_mic_test_enabled(&self, enabled: bool) {
        self.mic_test_enabled.store(enabled, Ordering::Relaxed);
    }

    pub fn is_mic_test_enabled(&self) -> bool {
        self.mic_test_enabled.load(Ordering::Relaxed)
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }

    pub fn current_mic_db(&self) -> f32 {
        f32::from_bits(self.mic_level_db_bits.load(Ordering::Relaxed))
    }

    pub fn is_self_speaking(&self) -> bool {
        self.self_speaking.load(Ordering::Relaxed)
    }

    pub fn set_peer_volume(&self, peer: UserId, gain: f32) {
        if let Ok(mut s) = self.shared.lock() {
            let g = gain.clamp(0.0, 2.0);
            s.peer_volumes.insert(peer, g);
            if let Some(ch) = s.peers.get_mut(&peer) {
                ch.gain = g;
            }
        }
    }

    pub fn get_peer_volume(&self, peer: UserId) -> f32 {
        self.shared
            .lock()
            .ok()
            .and_then(|s| s.peer_volumes.get(&peer).copied())
            .unwrap_or(1.0)
    }

    pub fn set_peer_muted(&self, peer: UserId, muted: bool) {
        if let Ok(mut s) = self.shared.lock() {
            s.peer_muted.insert(peer, muted);
            if let Some(ch) = s.peers.get_mut(&peer) {
                ch.muted = muted;
            }
        }
    }

    pub fn is_peer_muted(&self, peer: UserId) -> bool {
        self.shared
            .lock()
            .ok()
            .and_then(|s| s.peer_muted.get(&peer).copied())
            .unwrap_or(false)
    }

    /// Returns UserIds of remote peers currently speaking (spoke within last 350ms).
    pub fn speaking_peers(&self) -> Vec<UserId> {
        let now = Instant::now();
        let Ok(mut s) = self.shared.lock() else {
            return Vec::new();
        };
        let mut active = Vec::new();
        for (uid, ch) in s.peers.iter_mut() {
            if now.duration_since(ch.last_spoke) < Duration::from_millis(350) {
                ch.speaking = true;
                active.push(*uid);
            } else {
                ch.speaking = false;
            }
        }
        active
    }

    /// Push a received Opus voice datagram from a remote peer into the audio mixer.
    pub fn push_remote_voice(&self, packet: &VoicePacket) {
        if self.deafened.load(Ordering::Relaxed) {
            return;
        }
        let Ok(mut s) = self.shared.lock() else {
            return;
        };
        let default_gain = s.peer_volumes.get(&packet.sender).copied().unwrap_or(1.0);
        let default_muted = s.peer_muted.get(&packet.sender).copied().unwrap_or(false);
        let ch = match s.peers.entry(packet.sender) {
            std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::hash_map::Entry::Vacant(v) => match PeerAudioChannel::new() {
                Ok(mut p) => {
                    p.gain = default_gain;
                    p.muted = default_muted;
                    v.insert(p)
                }
                Err(_) => return,
            },
        };

        let mut decoded = [0.0f32; VOICE_FRAME_SAMPLES];
        if let Ok(samples) = ch
            .decoder
            .decode(&packet.opus_payload, VOICE_FRAME_SAMPLES, &mut decoded)
        {
            let slice = &decoded[..samples];
            let rms = compute_rms(slice);
            if rms > 0.008 {
                ch.last_spoke = Instant::now();
                ch.speaking = true;
            }
            if !ch.muted {
                // Keep jitter buffer bounded (~140ms max latency).
                if ch.pcm_queue.len() > VOICE_FRAME_SAMPLES * 7 {
                    let drop_n = ch.pcm_queue.len() - VOICE_FRAME_SAMPLES * 4;
                    ch.pcm_queue.drain(..drop_n);
                }
                ch.pcm_queue.extend(slice.iter().copied());
            }
        }
    }

    /// Push received stereo Opus screen-share audio into the output mixer.
    pub fn push_stream_audio(&self, opus_payload: &[u8]) {
        if self.deafened.load(Ordering::Relaxed) {
            return;
        }
        let Ok(mut s) = self.shared.lock() else {
            return;
        };
        let Some(ref mut sa) = s.stream_audio else {
            return;
        };
        let mut decoded = [0.0f32; VOICE_FRAME_SAMPLES * 2];
        if let Ok(samples_per_ch) = sa
            .decoder
            .decode(opus_payload, VOICE_FRAME_SAMPLES, &mut decoded)
        {
            let total = samples_per_ch * 2;
            if sa.pcm_queue.len() > VOICE_FRAME_SAMPLES * 2 * 8 {
                let drop_n = sa.pcm_queue.len() - VOICE_FRAME_SAMPLES * 2 * 4;
                sa.pcm_queue.drain(..drop_n);
            }
            sa.pcm_queue.extend(decoded[..total].iter().copied());
        }
    }

    /// Start live capture & playback streams. Captured Opus frames are forwarded to `on_packet`.
    pub fn start<F>(
        &self,
        my_user_id: UserId,
        space_id: String,
        channel_id: String,
        on_packet: F,
    ) -> MediaResult<()>
    where
        F: Fn(VoicePacket) + Send + Sync + 'static,
    {
        self.stop();

        let stop_flag = Arc::new(AtomicBool::new(false));
        if let Ok(mut guard) = self.worker_stop.lock() {
            *guard = Some(stop_flag.clone());
        }
        self.running.store(true, Ordering::Relaxed);

        let shared = self.shared.clone();
        let muted = self.muted.clone();
        let deafened = self.deafened.clone();
        let ptt_pressed = self.ptt_pressed.clone();
        let mic_test = self.mic_test_enabled.clone();
        let self_speaking = self.self_speaking.clone();
        let mic_level_bits = self.mic_level_db_bits.clone();
        let running = self.running.clone();
        let on_packet = Arc::new(on_packet);

        std::thread::Builder::new()
            .name("chudcord-voice-engine".into())
            .spawn(move || {
                let host = cpal::default_host();
                let settings = shared
                    .lock()
                    .map(|s| s.settings.clone())
                    .unwrap_or_default();

                // Resolve input & output devices.
                let input_device = resolve_input_device(&host, settings.input_device.as_deref());
                let output_device = resolve_output_device(&host, settings.output_device.as_deref());

                // Start playback output stream.
                let _out_stream = output_device.and_then(|dev| {
                    let supported = dev.default_output_config().ok()?;
                    let cfg: StreamConfig = supported.clone().into();
                    let out_channels = cfg.channels as usize;
                    let out_rate = cfg.sample_rate;
                    let shared_out = shared.clone();
                    let deafened_out = deafened.clone();
                    let mic_test_out = mic_test.clone();

                    let stream = match supported.sample_format() {
                        SampleFormat::F32 => dev
                            .build_output_stream(
                                cfg,
                                move |data: &mut [f32], _| {
                                    fill_output_buffer(
                                        data,
                                        out_channels,
                                        out_rate,
                                        &shared_out,
                                        deafened_out.load(Ordering::Relaxed),
                                        mic_test_out.load(Ordering::Relaxed),
                                    );
                                },
                                |err| warn!(error = %err, "voice output stream error"),
                                None,
                            )
                            .ok()?,
                        SampleFormat::I16 => dev
                            .build_output_stream(
                                cfg,
                                move |data: &mut [i16], _| {
                                    let mut tmp = vec![0.0f32; data.len()];
                                    fill_output_buffer(
                                        &mut tmp,
                                        out_channels,
                                        out_rate,
                                        &shared_out,
                                        deafened_out.load(Ordering::Relaxed),
                                        mic_test_out.load(Ordering::Relaxed),
                                    );
                                    for (dst, src) in data.iter_mut().zip(tmp.iter()) {
                                        *dst = (src.clamp(-1.0, 1.0) * 32767.0) as i16;
                                    }
                                },
                                |err| warn!(error = %err, "voice output i16 stream error"),
                                None,
                            )
                            .ok()?,
                        _ => return None,
                    };
                    let _ = stream.play();
                    debug!("ChudCord voice output stream started ({out_rate}Hz, {out_channels}ch)");
                    Some(stream)
                });

                // Start microphone capture -> RNNoise -> VAD/PTT -> Opus encoder pipeline.
                let _in_stream = input_device.and_then(|dev| {
                    let supported = dev.default_input_config().ok()?;
                    let cfg: StreamConfig = supported.clone().into();
                    let in_channels = cfg.channels as usize;
                    let in_rate = cfg.sample_rate;

                    let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<f32>>(64);
                    let tx_err = |err| warn!(error = %err, "voice input stream error");

                    let stream = match supported.sample_format() {
                        SampleFormat::F32 => dev
                            .build_input_stream(
                                cfg,
                                move |data: &[f32], _| {
                                    let mono = downmix_and_resample_to_48k(data, in_channels, in_rate);
                                    let _ = tx.try_send(mono);
                                },
                                tx_err,
                                None,
                            )
                            .ok()?,
                        SampleFormat::I16 => dev
                            .build_input_stream(
                                cfg,
                                move |data: &[i16], _| {
                                    let f32_buf: Vec<f32> =
                                        data.iter().map(|&s| s as f32 / 32768.0).collect();
                                    let mono =
                                        downmix_and_resample_to_48k(&f32_buf, in_channels, in_rate);
                                    let _ = tx.try_send(mono);
                                },
                                tx_err,
                                None,
                            )
                            .ok()?,
                        _ => return None,
                    };
                    let _ = stream.play();
                    debug!("ChudCord voice input stream started ({in_rate}Hz, {in_channels}ch)");

                    // Encoder worker thread consuming 48kHz mono PCM chunks.
                    let stop_enc = stop_flag.clone();
                    let shared_enc = shared.clone();
                    let muted_enc = muted.clone();
                    let ptt_enc = ptt_pressed.clone();
                    let mic_test_enc = mic_test.clone();
                    let speaking_enc = self_speaking.clone();
                    let db_bits_enc = mic_level_bits.clone();
                    let on_pkt = on_packet.clone();
                    let sp_id = space_id.clone();
                    let ch_id = channel_id.clone();

                    std::thread::Builder::new()
                        .name("chudcord-opus-encoder".into())
                        .spawn(move || {
                            let Ok(mut encoder) =
                                OpusEncoder::new(VOICE_SAMPLE_RATE as i32, 1, Application::Voip)
                            else {
                                warn!("failed to initialize Opus encoder");
                                return;
                            };
                            encoder.bitrate_bps = 48_000;
                            let mut denoiser = DenoiseState::new();
                            let mut pcm_accum: Vec<f32> = Vec::with_capacity(VOICE_FRAME_SAMPLES * 4);
                            let mut opus_buf = [0u8; 1275];
                            let mut seq: u32 = 0;
                            let mut last_vad_open = Instant::now() - Duration::from_secs(5);
                            let start_time = Instant::now();

                            while !stop_enc.load(Ordering::Relaxed) {
                                match rx.recv_timeout(Duration::from_millis(40)) {
                                    Ok(samples) => {
                                        pcm_accum.extend_from_slice(&samples);
                                        while pcm_accum.len() >= VOICE_FRAME_SAMPLES {
                                            let mut frame: Vec<f32> =
                                                pcm_accum.drain(..VOICE_FRAME_SAMPLES).collect();

                                            let cur_settings = shared_enc
                                                .lock()
                                                .map(|s| s.settings.clone())
                                                .unwrap_or_default();

                                            // Apply input gain.
                                            let gain = cur_settings.input_volume.clamp(0.0, 2.0);
                                            for s in &mut frame {
                                                *s = (*s * gain).clamp(-1.0, 1.0);
                                            }

                                            // Optional RNNoise neural noise suppression (two 480-sample 10ms frames).
                                            if cur_settings.rnnoise_enabled {
                                                let mut in_rn = [0.0f32; RNNOISE_FRAME_SAMPLES];
                                                let mut out_rn = [0.0f32; RNNOISE_FRAME_SAMPLES];
                                                for chunk in frame.chunks_exact_mut(RNNOISE_FRAME_SAMPLES) {
                                                    for (dst, &src) in in_rn.iter_mut().zip(chunk.iter()) {
                                                        *dst = src * 32767.0;
                                                    }
                                                    denoiser.process_frame(&mut out_rn, &in_rn);
                                                    for (dst, &src) in chunk.iter_mut().zip(out_rn.iter()) {
                                                        *dst = (src / 32767.0).clamp(-1.0, 1.0);
                                                    }
                                                }
                                            }

                                            let rms = compute_rms(&frame);
                                            let db = if rms > 1e-6 {
                                                (20.0 * rms.log10()).clamp(-90.0, 0.0)
                                            } else {
                                                -90.0
                                            };
                                            db_bits_enc.store(db.to_bits(), Ordering::Relaxed);

                                            // Feed local mic test monitor if enabled in Settings.
                                            if mic_test_enc.load(Ordering::Relaxed) {
                                                if let Ok(mut st) = shared_enc.lock() {
                                                    if st.mic_test_queue.len() > VOICE_FRAME_SAMPLES * 6 {
                                                        st.mic_test_queue.clear();
                                                    }
                                                    st.mic_test_queue.extend(frame.iter().copied());
                                                }
                                            }

                                            // Gate via Self-Mute + Push-to-Talk or VAD (with 280ms holdover).
                                            let is_muted = muted_enc.load(Ordering::Relaxed);
                                            let transmit = if is_muted {
                                                false
                                            } else if cur_settings.push_to_talk {
                                                ptt_enc.load(Ordering::Relaxed)
                                            } else {
                                                if db >= cur_settings.vad_threshold_db {
                                                    last_vad_open = Instant::now();
                                                }
                                                last_vad_open.elapsed() < Duration::from_millis(280)
                                            };

                                            speaking_enc.store(transmit && db > -65.0, Ordering::Relaxed);

                                            if transmit {
                                                if let Ok(len) = encoder.encode(
                                                    &frame,
                                                    VOICE_FRAME_SAMPLES,
                                                    &mut opus_buf,
                                                ) {
                                                    seq = seq.wrapping_add(1);
                                                    let pkt = VoicePacket {
                                                        space_id: sp_id.clone(),
                                                        channel_id: ch_id.clone(),
                                                        sender: my_user_id,
                                                        sequence: seq,
                                                        timestamp_ms: start_time.elapsed().as_millis() as u32,
                                                        opus_payload: opus_buf[..len].to_vec(),
                                                    };
                                                    on_pkt(pkt);
                                                }
                                            }
                                        }
                                    }
                                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                                }
                            }
                        })
                        .ok();

                    Some(stream)
                });

                // Keep CPAL streams alive until stopped.
                while !stop_flag.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(50));
                }

                self_speaking.store(false, Ordering::Relaxed);
                mic_level_bits.store((-90.0_f32).to_bits(), Ordering::Relaxed);
                running.store(false, Ordering::Relaxed);
            })
            .map_err(|e| MediaError::AudioDevice(e.to_string()))?;

        Ok(())
    }

    pub fn stop(&self) {
        if let Ok(mut guard) = self.worker_stop.lock() {
            if let Some(flag) = guard.take() {
                flag.store(true, Ordering::Relaxed);
            }
        }
        self.running.store(false, Ordering::Relaxed);
        self.self_speaking.store(false, Ordering::Relaxed);
        if let Ok(mut s) = self.shared.lock() {
            s.peers.clear();
            s.mic_test_queue.clear();
            if let Some(ref mut sa) = s.stream_audio {
                sa.pcm_queue.clear();
            }
        }
    }
}

impl Drop for VoiceEngine {
    fn drop(&mut self) {
        self.stop();
    }
}

impl AudioBackend for VoiceEngine {
    fn list_input_devices(&self) -> MediaResult<Vec<AudioDeviceInfo>> {
        Ok(Self::list_input_devices_static())
    }

    fn list_output_devices(&self) -> MediaResult<Vec<AudioDeviceInfo>> {
        Ok(Self::list_output_devices_static())
    }
}

fn resolve_input_device(host: &cpal::Host, preferred_name: Option<&str>) -> Option<cpal::Device> {
    if let Some(target) = preferred_name {
        if let Ok(devs) = host.input_devices() {
            for dev in devs {
                if let Ok(desc) = dev.description() {
                    if desc.name() == target {
                        return Some(dev);
                    }
                }
            }
        }
    }
    host.default_input_device()
}

fn resolve_output_device(host: &cpal::Host, preferred_name: Option<&str>) -> Option<cpal::Device> {
    if let Some(target) = preferred_name {
        if let Ok(devs) = host.output_devices() {
            for dev in devs {
                if let Ok(desc) = dev.description() {
                    if desc.name() == target {
                        return Some(dev);
                    }
                }
            }
        }
    }
    host.default_output_device()
}

fn fill_output_buffer(
    out: &mut [f32],
    channels: usize,
    out_rate: u32,
    shared: &Arc<Mutex<SharedVoiceState>>,
    deafened: bool,
    mic_test: bool,
) {
    out.fill(0.0);
    if deafened && !mic_test {
        return;
    }
    let Ok(mut state) = shared.lock() else {
        return;
    };
    let master_vol = state.settings.output_volume.clamp(0.0, 2.0);
    let stream_vol = state.settings.stream_volume.clamp(0.0, 2.0);
    let frames = out.len() / channels.max(1);
    let step = VOICE_SAMPLE_RATE as f64 / out_rate.max(8000) as f64;
    let mut frac = 0.0f64;

    for f in 0..frames {
        let mut left = 0.0f32;
        let mut right = 0.0f32;

        // Consume one 48kHz sample per step (simple zero-drop resampler for common 44.1/48kHz rates).
        let advance = (frac + step).floor() as usize;
        frac = (frac + step) - advance as f64;

        if !deafened {
            for peer in state.peers.values_mut() {
                if peer.muted || peer.pcm_queue.is_empty() {
                    continue;
                }
                let mut sample = 0.0f32;
                for _ in 0..advance.max(1) {
                    if let Some(s) = peer.pcm_queue.pop_front() {
                        sample = s;
                    }
                }
                let scaled = sample * peer.gain;
                left += scaled;
                right += scaled;
            }

            if let Some(ref mut sa) = state.stream_audio {
                if sa.pcm_queue.len() >= 2 {
                    let mut sl = 0.0f32;
                    let mut sr = 0.0f32;
                    for _ in 0..advance.max(1) {
                        if sa.pcm_queue.len() >= 2 {
                            sl = sa.pcm_queue.pop_front().unwrap_or(0.0);
                            sr = sa.pcm_queue.pop_front().unwrap_or(0.0);
                        }
                    }
                    left += sl * stream_vol;
                    right += sr * stream_vol;
                }
            }
        }

        if mic_test && !state.mic_test_queue.is_empty() {
            let mut m = 0.0f32;
            for _ in 0..advance.max(1) {
                if let Some(s) = state.mic_test_queue.pop_front() {
                    m = s;
                }
            }
            left += m;
            right += m;
        }

        // Soft limiter (`tanh`) to prevent harsh digital clipping when multiple friends talk.
        let l_out = (left * master_vol).tanh();
        let r_out = (right * master_vol).tanh();

        let base = f * channels;
        if channels == 1 {
            out[base] = (l_out + r_out) * 0.5;
        } else if channels >= 2 {
            out[base] = l_out;
            out[base + 1] = r_out;
            for c in 2..channels {
                out[base + c] = 0.0;
            }
        }
    }
}

pub fn downmix_and_resample_to_48k(input: &[f32], channels: usize, in_rate: u32) -> Vec<f32> {
    let ch = channels.max(1);
    let frames = input.len() / ch;
    let mut mono = Vec::with_capacity(frames);
    for f in 0..frames {
        let mut sum = 0.0f32;
        for c in 0..ch {
            sum += input[f * ch + c];
        }
        mono.push(sum / ch as f32);
    }
    if in_rate == VOICE_SAMPLE_RATE || mono.len() < 2 {
        return mono;
    }
    let ratio = VOICE_SAMPLE_RATE as f64 / in_rate as f64;
    let out_len = ((mono.len() as f64) * ratio).round() as usize;
    let mut resampled = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let src_pos = i as f64 / ratio;
        let idx = src_pos.floor() as usize;
        let t = (src_pos - idx as f64) as f32;
        let a = mono[idx.min(mono.len() - 1)];
        let b = mono[(idx + 1).min(mono.len() - 1)];
        resampled.push(a + (b - a) * t);
    }
    resampled
}

fn compute_rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f32 = samples.iter().map(|s| s * s).sum();
    (sum_sq / samples.len() as f32).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opus_and_rnnoise_pipeline_roundtrip() {
        let mut enc = OpusEncoder::new(VOICE_SAMPLE_RATE as i32, 1, Application::Voip).unwrap();
        enc.bitrate_bps = 48_000;
        let mut dec = OpusDecoder::new(VOICE_SAMPLE_RATE as i32, 1).unwrap();
        let mut denoise = DenoiseState::new();

        // Generate 20ms 440Hz tone at 48kHz.
        let mut pcm: Vec<f32> = (0..VOICE_FRAME_SAMPLES)
            .map(|i| {
                (2.0 * std::f32::consts::PI * 440.0 * i as f32 / VOICE_SAMPLE_RATE as f32).sin()
                    * 0.4
            })
            .collect();

        // Run RNNoise on both 10ms subframes.
        let mut in_rn = [0.0f32; RNNOISE_FRAME_SAMPLES];
        let mut out_rn = [0.0f32; RNNOISE_FRAME_SAMPLES];
        for chunk in pcm.chunks_exact_mut(RNNOISE_FRAME_SAMPLES) {
            for (d, &s) in in_rn.iter_mut().zip(chunk.iter()) {
                *d = s * 32767.0;
            }
            denoise.process_frame(&mut out_rn, &in_rn);
            for (d, &s) in chunk.iter_mut().zip(out_rn.iter()) {
                *d = (s / 32767.0).clamp(-1.0, 1.0);
            }
        }

        let mut packet = [0u8; 1275];
        let n = enc.encode(&pcm, VOICE_FRAME_SAMPLES, &mut packet).unwrap();
        assert!(n > 2 && n < 400);

        let mut decoded = [0.0f32; VOICE_FRAME_SAMPLES];
        let out_n = dec.decode(&packet[..n], VOICE_FRAME_SAMPLES, &mut decoded).unwrap();
        assert_eq!(out_n, VOICE_FRAME_SAMPLES);
    }
}
