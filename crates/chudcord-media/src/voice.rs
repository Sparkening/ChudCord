use std::collections::{HashMap, VecDeque};
use std::io::Cursor;
use std::sync::{
    atomic::{AtomicBool, AtomicU32, Ordering},
    Arc, Mutex,
};
use std::time::{Duration, Instant};

use chudcord_core::identity::UserId;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, StreamConfig};
use nnnoiseless::DenoiseState;
use rodio::{Decoder, Source};
use rusty_opus::{Application, OpusDecoder, OpusEncoder};
use tracing::{debug, warn};

use crate::clips::ClipBuffer;
use crate::{AudioBackend, AudioDeviceInfo, MediaError, MediaResult, VoicePacket};

pub const VOICE_SAMPLE_RATE: u32 = 48_000;
pub const VOICE_FRAME_SAMPLES: usize = 960; // 20 ms at 48 kHz per channel
pub const VOICE_STEREO_SAMPLES: usize = VOICE_FRAME_SAMPLES * 2;
pub const RNNOISE_FRAME_SAMPLES: usize = DenoiseState::FRAME_SIZE; // 480 samples (10 ms)
const MAX_SOUNDBOARD_SAMPLES: usize = (VOICE_SAMPLE_RATE as usize) * 2 * 10; // 10s stereo cap

pub fn voice_sample_rate() -> u32 {
    VOICE_SAMPLE_RATE
}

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
    pub opus_bitrate_kbps: u32,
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
            opus_bitrate_kbps: 384,
        }
    }
}

struct PeerAudioChannel {
    decoder: OpusDecoder,
    pcm_queue: VecDeque<f32>, // interleaved stereo 48kHz
    gain: f32,
    muted: bool,
    last_spoke: Instant,
    speaking: bool,
}

impl PeerAudioChannel {
    fn new() -> MediaResult<Self> {
        // Libopus stereo decoder transparently decodes both mono and stereo packets.
        let decoder = OpusDecoder::new(VOICE_SAMPLE_RATE as i32, 2)
            .map_err(|e| MediaError::Codec(format!("opus stereo decoder init: {e:?}")))?;
        Ok(Self {
            decoder,
            pcm_queue: VecDeque::with_capacity(VOICE_STEREO_SAMPLES * 8),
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
            pcm_queue: VecDeque::with_capacity(VOICE_STEREO_SAMPLES * 8),
        })
    }
}

struct SharedVoiceState {
    settings: VoiceSettingsSnapshot,
    peers: HashMap<UserId, PeerAudioChannel>,
    stream_audio: Option<StreamAudioChannel>,
    soundboard_tx_queue: VecDeque<f32>,    // interleaved stereo 48kHz outbound
    soundboard_local_queue: VecDeque<f32>, // interleaved stereo 48kHz local playback
    mic_test_queue: VecDeque<f32>,         // interleaved stereo 48kHz monitor
    peer_volumes: HashMap<UserId, f32>,
    peer_muted: HashMap<UserId, bool>,
}

/// Real-time P2P Voice Engine powered by `cpal` (WASAPI/CoreAudio/PipeWire),
/// `nnnoiseless` (pure-Rust RNNoise), and `rusty-opus` (48kHz Stereo Opus up to 384 kbps).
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
    mic_test_only_stop: Mutex<Option<Arc<AtomicBool>>>,
    clip_buffer: Arc<Mutex<Option<Arc<ClipBuffer>>>>,
    last_device_warning: Arc<Mutex<Option<String>>>,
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
                soundboard_tx_queue: VecDeque::with_capacity(VOICE_STEREO_SAMPLES * 8),
                soundboard_local_queue: VecDeque::with_capacity(VOICE_STEREO_SAMPLES * 8),
                mic_test_queue: VecDeque::with_capacity(VOICE_STEREO_SAMPLES * 8),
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
            mic_test_only_stop: Mutex::new(None),
            clip_buffer: Arc::new(Mutex::new(None)),
            last_device_warning: Arc::new(Mutex::new(None)),
        }
    }

    pub fn attach_clip_buffer(&self, buf: Option<Arc<ClipBuffer>>) {
        if let Ok(mut g) = self.clip_buffer.lock() {
            *g = buf;
        }
    }

    pub fn device_warning(&self) -> Option<String> {
        self.last_device_warning.lock().ok().and_then(|g| g.clone())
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

    pub fn start_mic_test(&self) -> MediaResult<()> {
        self.mic_test_enabled.store(true, Ordering::Relaxed);
        if self.running.load(Ordering::Relaxed) {
            return Ok(());
        }
        self.stop_mic_test_thread();
        let stop_flag = Arc::new(AtomicBool::new(false));
        if let Ok(mut g) = self.mic_test_only_stop.lock() {
            *g = Some(stop_flag.clone());
        }
        let shared = self.shared.clone();
        let mic_level_bits = self.mic_level_db_bits.clone();
        let self_speaking = self.self_speaking.clone();
        let warn_slot = self.last_device_warning.clone();
        let mic_test = self.mic_test_enabled.clone();
        let deafened = self.deafened.clone();
        let clip_buf = self.clip_buffer.clone();

        std::thread::Builder::new()
            .name("chudcord-mic-test".into())
            .spawn(move || {
                let host = cpal::default_host();
                let settings = shared
                    .lock()
                    .map(|s| s.settings.clone())
                    .unwrap_or_default();
                let input_device = resolve_input_device(&host, settings.input_device.as_deref());
                let output_device = resolve_output_device(&host, settings.output_device.as_deref());

                let mut warnings = Vec::new();
                if input_device.is_none() {
                    warnings.push("No microphone device detected.".to_string());
                }
                if output_device.is_none() {
                    warnings.push("No output speaker device detected.".to_string());
                }
                if let Ok(mut w) = warn_slot.lock() {
                    *w = if warnings.is_empty() {
                        None
                    } else {
                        Some(warnings.join(" "))
                    };
                }

                let _out = output_device.and_then(|dev| {
                    build_output_stream(dev, shared.clone(), deafened.clone(), mic_test.clone(), clip_buf.clone())
                });
                let _in = input_device.and_then(|dev| {
                    let supported = dev.default_input_config().ok()?;
                    let cfg: StreamConfig = supported.clone().into();
                    let in_ch = cfg.channels as usize;
                    let in_rate = cfg.sample_rate;
                    let shared_in = shared.clone();
                    let db_bits = mic_level_bits.clone();
                    let spk = self_speaking.clone();
                    let s = match supported.sample_format() {
                        SampleFormat::F32 => dev
                            .build_input_stream(
                                cfg,
                                move |data: &[f32], _| {
                                    let mono = downmix_and_resample_to_48k(data, in_ch, in_rate);
                                    push_mic_test_chunk(&mono, &shared_in, &db_bits, &spk);
                                },
                                |e| warn!(error = %e, "mic test input error"),
                                None,
                            )
                            .ok()?,
                        SampleFormat::I16 => dev
                            .build_input_stream(
                                cfg,
                                move |data: &[i16], _| {
                                    let f: Vec<f32> = data.iter().map(|&v| v as f32 / 32768.0).collect();
                                    let mono = downmix_and_resample_to_48k(&f, in_ch, in_rate);
                                    push_mic_test_chunk(&mono, &shared_in, &db_bits, &spk);
                                },
                                |e| warn!(error = %e, "mic test i16 input error"),
                                None,
                            )
                            .ok()?,
                        _ => return None,
                    };
                    let _ = s.play();
                    Some(s)
                });

                while !stop_flag.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(40));
                }
                mic_level_bits.store((-90.0_f32).to_bits(), Ordering::Relaxed);
                self_speaking.store(false, Ordering::Relaxed);
            })
            .map_err(|e| MediaError::AudioDevice(e.to_string()))?;
        Ok(())
    }

    pub fn stop_mic_test(&self) {
        self.mic_test_enabled.store(false, Ordering::Relaxed);
        self.stop_mic_test_thread();
        if let Ok(mut s) = self.shared.lock() {
            s.mic_test_queue.clear();
        }
    }

    fn stop_mic_test_thread(&self) {
        if let Ok(mut g) = self.mic_test_only_stop.lock() {
            if let Some(f) = g.take() {
                f.store(true, Ordering::Relaxed);
            }
        }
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

    /// Inject interleaved stereo 48kHz PCM into both the local speaker monitor and the outbound
    /// Opus encoder mix (forces transmission even while mic VAD is closed).
    pub fn inject_soundboard_pcm(&self, stereo_48k: &[f32], gain: f32) {
        if stereo_48k.is_empty() {
            return;
        }
        let g = gain.clamp(0.0, 2.0);
        let limit = stereo_48k.len().min(MAX_SOUNDBOARD_SAMPLES);
        let Ok(mut s) = self.shared.lock() else {
            return;
        };
        if s.soundboard_tx_queue.len() > MAX_SOUNDBOARD_SAMPLES {
            let drop_n = s.soundboard_tx_queue.len() - MAX_SOUNDBOARD_SAMPLES / 2;
            s.soundboard_tx_queue.drain(..drop_n);
        }
        if s.soundboard_local_queue.len() > MAX_SOUNDBOARD_SAMPLES {
            let drop_n = s.soundboard_local_queue.len() - MAX_SOUNDBOARD_SAMPLES / 2;
            s.soundboard_local_queue.drain(..drop_n);
        }
        for &sample in &stereo_48k[..limit] {
            let scaled = (sample * g).clamp(-1.0, 1.0);
            s.soundboard_tx_queue.push_back(scaled);
            s.soundboard_local_queue.push_back(scaled);
        }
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

    /// Push a received Opus voice datagram (mono or stereo) from a remote peer into the audio mixer.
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

        let mut decoded = [0.0f32; VOICE_STEREO_SAMPLES];
        if let Ok(samples_per_ch) = ch
            .decoder
            .decode(&packet.opus_payload, VOICE_FRAME_SAMPLES, &mut decoded)
        {
            let total = samples_per_ch * 2;
            let slice = &decoded[..total];
            let rms = compute_rms(slice);
            if rms > 0.008 {
                ch.last_spoke = Instant::now();
                ch.speaking = true;
            }
            if !ch.muted {
                if ch.pcm_queue.len() > VOICE_STEREO_SAMPLES * 7 {
                    let drop_n = ch.pcm_queue.len() - VOICE_STEREO_SAMPLES * 4;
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
        let mut decoded = [0.0f32; VOICE_STEREO_SAMPLES];
        if let Ok(samples_per_ch) = sa
            .decoder
            .decode(opus_payload, VOICE_FRAME_SAMPLES, &mut decoded)
        {
            let total = samples_per_ch * 2;
            if sa.pcm_queue.len() > VOICE_STEREO_SAMPLES * 8 {
                let drop_n = sa.pcm_queue.len() - VOICE_STEREO_SAMPLES * 4;
                sa.pcm_queue.drain(..drop_n);
            }
            sa.pcm_queue.extend(decoded[..total].iter().copied());
        }
    }

    /// Start live capture & playback streams with stereo Opus up to 384 kbps.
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
        self.stop_mic_test_thread();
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
        let clip_buf = self.clip_buffer.clone();
        let warn_slot = self.last_device_warning.clone();
        let on_packet = Arc::new(on_packet);

        std::thread::Builder::new()
            .name("chudcord-voice-engine".into())
            .spawn(move || {
                let host = cpal::default_host();
                let settings = shared
                    .lock()
                    .map(|s| s.settings.clone())
                    .unwrap_or_default();

                let input_device = resolve_input_device(&host, settings.input_device.as_deref());
                let output_device = resolve_output_device(&host, settings.output_device.as_deref());

                let mut warnings = Vec::new();
                if input_device.is_none() {
                    warnings.push("No microphone detected — listen-only mode.".to_string());
                }
                if output_device.is_none() {
                    warnings.push("No audio output device detected.".to_string());
                }
                if let Ok(mut w) = warn_slot.lock() {
                    *w = if warnings.is_empty() {
                        None
                    } else {
                        Some(warnings.join(" "))
                    };
                }

                let _out_stream = output_device.and_then(|dev| {
                    build_output_stream(
                        dev,
                        shared.clone(),
                        deafened.clone(),
                        mic_test.clone(),
                        clip_buf.clone(),
                    )
                });

                // Channel feeding microphone PCM (mono 48kHz) to the stereo Opus encoder.
                let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<f32>>(64);
                let _in_stream = input_device.and_then(|dev| {
                    let supported = dev.default_input_config().ok()?;
                    let cfg: StreamConfig = supported.clone().into();
                    let in_channels = cfg.channels as usize;
                    let in_rate = cfg.sample_rate;
                    let tx_err = |err| warn!(error = %err, "voice input stream error");

                    let stream = match supported.sample_format() {
                        SampleFormat::F32 => dev
                            .build_input_stream(
                                cfg,
                                move |data: &[f32], _| {
                                    let mono =
                                        downmix_and_resample_to_48k(data, in_channels, in_rate);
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
                    Some(stream)
                });

                // Dedicated stereo Opus encoder worker (runs even without mic so soundboard clips transmit!).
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

                let enc_handle = std::thread::Builder::new()
                    .name("chudcord-opus-encoder".into())
                    .spawn(move || {
                        let Ok(mut encoder) =
                            OpusEncoder::new(VOICE_SAMPLE_RATE as i32, 2, Application::Audio)
                        else {
                            warn!("failed to initialize stereo Opus encoder");
                            return;
                        };
                        encoder.bitrate_bps = 384_000;
                        let mut denoiser = DenoiseState::new();
                        let mut pcm_accum: Vec<f32> = Vec::with_capacity(VOICE_FRAME_SAMPLES * 4);
                        let mut opus_buf = [0u8; 4000];
                        let mut seq: u32 = 0;
                        let mut last_vad_open = Instant::now() - Duration::from_secs(5);
                        let start_time = Instant::now();

                        while !stop_enc.load(Ordering::Relaxed) {
                            let has_sb = shared_enc
                                .lock()
                                .map(|s| !s.soundboard_tx_queue.is_empty())
                                .unwrap_or(false);

                            let frame_opt = match rx.recv_timeout(Duration::from_millis(20)) {
                                Ok(samples) => {
                                    pcm_accum.extend_from_slice(&samples);
                                    if pcm_accum.len() >= VOICE_FRAME_SAMPLES {
                                        Some(
                                            pcm_accum
                                                .drain(..VOICE_FRAME_SAMPLES)
                                                .collect::<Vec<f32>>(),
                                        )
                                    } else {
                                        None
                                    }
                                }
                                Err(std::sync::mpsc::RecvTimeoutError::Timeout) if has_sb => {
                                    Some(vec![0.0f32; VOICE_FRAME_SAMPLES])
                                }
                                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => None,
                                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) if has_sb => {
                                    std::thread::sleep(Duration::from_millis(20));
                                    Some(vec![0.0f32; VOICE_FRAME_SAMPLES])
                                }
                                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                            };

                            let Some(mut mono) = frame_opt else {
                                continue;
                            };

                            let cur_settings = shared_enc
                                .lock()
                                .map(|s| s.settings.clone())
                                .unwrap_or_default();
                            encoder.bitrate_bps =
                                (cur_settings.opus_bitrate_kbps.clamp(32, 384) * 1000) as i32;

                            // Apply mic gain.
                            let gain = cur_settings.input_volume.clamp(0.0, 2.0);
                            for s in &mut mono {
                                *s = (*s * gain).clamp(-1.0, 1.0);
                            }

                            // Optional RNNoise neural noise suppression (two 480-sample 10ms frames).
                            if cur_settings.rnnoise_enabled {
                                let mut in_rn = [0.0f32; RNNOISE_FRAME_SAMPLES];
                                let mut out_rn = [0.0f32; RNNOISE_FRAME_SAMPLES];
                                for chunk in mono.chunks_exact_mut(RNNOISE_FRAME_SAMPLES) {
                                    for (dst, &src) in in_rn.iter_mut().zip(chunk.iter()) {
                                        *dst = src * 32767.0;
                                    }
                                    denoiser.process_frame(&mut out_rn, &in_rn);
                                    for (dst, &src) in chunk.iter_mut().zip(out_rn.iter()) {
                                        *dst = (src / 32767.0).clamp(-1.0, 1.0);
                                    }
                                }
                            }

                            let rms = compute_rms(&mono);
                            let db = if rms > 1e-6 {
                                (20.0 * rms.log10()).clamp(-90.0, 0.0)
                            } else {
                                -90.0
                            };
                            db_bits_enc.store(db.to_bits(), Ordering::Relaxed);

                            if mic_test_enc.load(Ordering::Relaxed) {
                                if let Ok(mut st) = shared_enc.lock() {
                                    if st.mic_test_queue.len() > VOICE_STEREO_SAMPLES * 6 {
                                        st.mic_test_queue.clear();
                                    }
                                    for &s in &mono {
                                        st.mic_test_queue.push_back(s);
                                        st.mic_test_queue.push_back(s);
                                    }
                                }
                            }

                            let is_muted = muted_enc.load(Ordering::Relaxed);
                            let mic_transmit = if is_muted {
                                false
                            } else if cur_settings.push_to_talk {
                                ptt_enc.load(Ordering::Relaxed)
                            } else {
                                if db >= cur_settings.vad_threshold_db {
                                    last_vad_open = Instant::now();
                                }
                                last_vad_open.elapsed() < Duration::from_millis(280)
                            };

                            // Mix outbound stereo frame (mic + optional soundboard clip).
                            let mut stereo = Vec::with_capacity(VOICE_STEREO_SAMPLES);
                            let mut sb_active = false;
                            if let Ok(mut st) = shared_enc.lock() {
                                for &m in &mono {
                                    let mic_s = if mic_transmit { m } else { 0.0 };
                                    let sl = st.soundboard_tx_queue.pop_front();
                                    let sr = st.soundboard_tx_queue.pop_front();
                                    if sl.is_some() || sr.is_some() {
                                        sb_active = true;
                                    }
                                    stereo.push((mic_s + sl.unwrap_or(0.0)).tanh());
                                    stereo.push((mic_s + sr.unwrap_or(0.0)).tanh());
                                }
                            } else {
                                for &m in &mono {
                                    let s = if mic_transmit { m } else { 0.0 };
                                    stereo.push(s);
                                    stereo.push(s);
                                }
                            }

                            speaking_enc.store(
                                (mic_transmit && db > -65.0) || sb_active,
                                Ordering::Relaxed,
                            );

                            if mic_transmit || sb_active {
                                if let Ok(len) = encoder.encode(
                                    &stereo,
                                    VOICE_FRAME_SAMPLES,
                                    &mut opus_buf,
                                ) {
                                    seq = seq.wrapping_add(1);
                                    on_pkt(VoicePacket {
                                        space_id: sp_id.clone(),
                                        channel_id: ch_id.clone(),
                                        sender: my_user_id,
                                        sequence: seq,
                                        timestamp_ms: start_time.elapsed().as_millis() as u32,
                                        opus_payload: opus_buf[..len].to_vec(),
                                    });
                                }
                            }
                        }
                    })
                    .ok();

                while !stop_flag.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(50));
                }
                if let Some(h) = enc_handle {
                    let _ = h.join();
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
            s.soundboard_tx_queue.clear();
            s.soundboard_local_queue.clear();
            if let Some(ref mut sa) = s.stream_audio {
                sa.pcm_queue.clear();
            }
        }
    }
}

impl Drop for VoiceEngine {
    fn drop(&mut self) {
        self.stop_mic_test_thread();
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

/// Helper for hardware-independent encoding of a single 20ms stereo Opus frame up to 384 kbps.
pub fn encode_opus_stereo_frame(pcm_stereo_48k: &[f32], bitrate_kbps: u32) -> MediaResult<Vec<u8>> {
    if pcm_stereo_48k.len() < VOICE_STEREO_SAMPLES {
        return Err(MediaError::Codec("expected 960 stereo frames (1920 f32)".into()));
    }
    let mut enc = OpusEncoder::new(VOICE_SAMPLE_RATE as i32, 2, Application::Audio)
        .map_err(|e| MediaError::Codec(format!("opus stereo enc: {e:?}")))?;
    enc.bitrate_bps = (bitrate_kbps.clamp(32, 384) * 1000) as i32;
    let mut out = [0u8; 4000];
    let n = enc
        .encode(&pcm_stereo_48k[..VOICE_STEREO_SAMPLES], VOICE_FRAME_SAMPLES, &mut out)
        .map_err(|e| MediaError::Codec(format!("opus encode: {e:?}")))?;
    Ok(out[..n].to_vec())
}

/// Helper for hardware-independent decoding of a stereo Opus frame into 48kHz interleaved f32.
pub fn decode_opus_stereo_frame(opus: &[u8]) -> MediaResult<Vec<f32>> {
    let mut dec = OpusDecoder::new(VOICE_SAMPLE_RATE as i32, 2)
        .map_err(|e| MediaError::Codec(format!("opus stereo dec: {e:?}")))?;
    let mut out = vec![0.0f32; VOICE_STEREO_SAMPLES];
    let n = dec
        .decode(opus, VOICE_FRAME_SAMPLES, &mut out)
        .map_err(|e| MediaError::Codec(format!("opus decode: {e:?}")))?;
    out.truncate(n * 2);
    Ok(out)
}

/// Decode an Ogg/MP3/WAV/FLAC byte buffer into interleaved stereo 48kHz f32 PCM + duration in ms.
pub fn decode_audio_to_stereo_48k(bytes: &[u8]) -> MediaResult<(Vec<f32>, u32)> {
    let decoder = Decoder::try_from(Cursor::new(bytes.to_vec()))
        .map_err(|e| MediaError::Codec(format!("audio decode failed: {e}")))?;
    let channels = decoder.channels().get().max(1) as usize;
    let src_rate = decoder.sample_rate().get().max(8000);
    let max_src_samples = (src_rate as usize) * channels * 10; // cap 10s
    let raw: Vec<f32> = decoder.take(max_src_samples).collect();
    if raw.is_empty() {
        return Err(MediaError::Codec("audio clip is empty".into()));
    }
    let frames = raw.len() / channels;
    let mut stereo = Vec::with_capacity(frames * 2);
    for f in 0..frames {
        let l = raw[f * channels];
        let r = if channels >= 2 { raw[f * channels + 1] } else { l };
        stereo.push(l);
        stereo.push(r);
    }
    let resampled = if src_rate == VOICE_SAMPLE_RATE || frames < 2 {
        stereo
    } else {
        let ratio = VOICE_SAMPLE_RATE as f64 / src_rate as f64;
        let out_frames = ((frames as f64) * ratio).round() as usize;
        let mut out = Vec::with_capacity(out_frames * 2);
        for i in 0..out_frames {
            let pos = i as f64 / ratio;
            let idx = (pos.floor() as usize).min(frames - 1);
            let next = (idx + 1).min(frames - 1);
            let t = (pos - idx as f64) as f32;
            out.push(stereo[idx * 2] + (stereo[next * 2] - stereo[idx * 2]) * t);
            out.push(stereo[idx * 2 + 1] + (stereo[next * 2 + 1] - stereo[idx * 2 + 1]) * t);
        }
        out
    };
    let duration_ms = ((resampled.len() / 2) as u64 * 1000 / VOICE_SAMPLE_RATE as u64) as u32;
    Ok((resampled, duration_ms))
}

/// Synthesize a crisp 48kHz stereo entrance chime preset (`chime`, `fanfare`, `pop`, `cyber`).
pub fn synthesize_entrance_pcm(preset: &str) -> Vec<f32> {
    let notes: &[(f32, u32, f32)] = match preset {
        "fanfare" => &[(523.25, 90, 0.24), (659.25, 90, 0.24), (783.99, 100, 0.24), (1046.5, 220, 0.22)],
        "pop" => &[(392.0, 55, 0.26), (784.0, 85, 0.22)],
        "cyber" => &[(261.63, 70, 0.20), (523.25, 70, 0.20), (987.77, 140, 0.18)],
        _ => &[(523.25, 80, 0.22), (659.25, 100, 0.22), (783.99, 140, 0.20)],
    };
    let mut pcm = Vec::new();
    for &(freq, ms, vol) in notes {
        let len = (VOICE_SAMPLE_RATE as usize * ms as usize) / 1000;
        let fade = (VOICE_SAMPLE_RATE as usize * 8) / 1000;
        for i in 0..len {
            let env = if i < fade {
                i as f32 / fade.max(1) as f32
            } else if i + fade > len {
                (len - i) as f32 / fade.max(1) as f32
            } else {
                1.0
            };
            let s = (2.0 * std::f32::consts::PI * freq * i as f32 / VOICE_SAMPLE_RATE as f32)
                .sin()
                * vol
                * env;
            pcm.push(s);
            pcm.push(s);
        }
    }
    pcm
}

fn push_mic_test_chunk(
    mono: &[f32],
    shared: &Arc<Mutex<SharedVoiceState>>,
    db_bits: &AtomicU32,
    speaking: &AtomicBool,
) {
    let rms = compute_rms(mono);
    let db = if rms > 1e-6 {
        (20.0 * rms.log10()).clamp(-90.0, 0.0)
    } else {
        -90.0
    };
    db_bits.store(db.to_bits(), Ordering::Relaxed);
    let thresh = shared
        .lock()
        .map(|s| s.settings.vad_threshold_db)
        .unwrap_or(-45.0);
    speaking.store(db >= thresh, Ordering::Relaxed);
    if let Ok(mut st) = shared.lock() {
        if st.mic_test_queue.len() > VOICE_STEREO_SAMPLES * 6 {
            st.mic_test_queue.clear();
        }
        let gain = st.settings.input_volume.clamp(0.0, 2.0);
        for &s in mono {
            let v = (s * gain).clamp(-1.0, 1.0);
            st.mic_test_queue.push_back(v);
            st.mic_test_queue.push_back(v);
        }
    }
}

fn build_output_stream(
    dev: cpal::Device,
    shared: Arc<Mutex<SharedVoiceState>>,
    deafened: Arc<AtomicBool>,
    mic_test: Arc<AtomicBool>,
    clip_buf: Arc<Mutex<Option<Arc<ClipBuffer>>>>,
) -> Option<cpal::Stream> {
    let supported = dev.default_output_config().ok()?;
    let cfg: StreamConfig = supported.clone().into();
    let out_channels = cfg.channels as usize;
    let out_rate = cfg.sample_rate;

    let stream = match supported.sample_format() {
        SampleFormat::F32 => dev
            .build_output_stream(
                cfg,
                move |data: &mut [f32], _| {
                    fill_output_buffer(
                        data,
                        out_channels,
                        out_rate,
                        &shared,
                        deafened.load(Ordering::Relaxed),
                        mic_test.load(Ordering::Relaxed),
                        &clip_buf,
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
                        &shared,
                        deafened.load(Ordering::Relaxed),
                        mic_test.load(Ordering::Relaxed),
                        &clip_buf,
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
    clip_buf: &Arc<Mutex<Option<Arc<ClipBuffer>>>>,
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

    let tap_clip = clip_buf
        .lock()
        .ok()
        .and_then(|g| g.clone())
        .filter(|b| b.is_enabled());
    let mut clip_pcm = if tap_clip.is_some() {
        Vec::with_capacity(frames * 2)
    } else {
        Vec::new()
    };

    for f in 0..frames {
        let mut left = 0.0f32;
        let mut right = 0.0f32;

        let advance = (frac + step).floor() as usize;
        frac = (frac + step) - advance as f64;

        if !deafened {
            for peer in state.peers.values_mut() {
                if peer.muted || peer.pcm_queue.len() < 2 {
                    continue;
                }
                let mut pl = 0.0f32;
                let mut pr = 0.0f32;
                for _ in 0..advance.max(1) {
                    if peer.pcm_queue.len() >= 2 {
                        pl = peer.pcm_queue.pop_front().unwrap_or(0.0);
                        pr = peer.pcm_queue.pop_front().unwrap_or(0.0);
                    }
                }
                left += pl * peer.gain;
                right += pr * peer.gain;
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

            if state.soundboard_local_queue.len() >= 2 {
                let mut sbl = 0.0f32;
                let mut sbr = 0.0f32;
                for _ in 0..advance.max(1) {
                    if state.soundboard_local_queue.len() >= 2 {
                        sbl = state.soundboard_local_queue.pop_front().unwrap_or(0.0);
                        sbr = state.soundboard_local_queue.pop_front().unwrap_or(0.0);
                    }
                }
                left += sbl;
                right += sbr;
            }
        }

        if mic_test && state.mic_test_queue.len() >= 2 {
            let mut ml = 0.0f32;
            let mut mr = 0.0f32;
            for _ in 0..advance.max(1) {
                if state.mic_test_queue.len() >= 2 {
                    ml = state.mic_test_queue.pop_front().unwrap_or(0.0);
                    mr = state.mic_test_queue.pop_front().unwrap_or(0.0);
                }
            }
            left += ml;
            right += mr;
        }

        let l_out = (left * master_vol).tanh();
        let r_out = (right * master_vol).tanh();

        if tap_clip.is_some() {
            clip_pcm.push(l_out);
            clip_pcm.push(r_out);
        }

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

    drop(state);
    if let Some(cb) = tap_clip {
        if clip_pcm.iter().any(|&v| v.abs() > 1e-4) {
            cb.push_audio_stereo_48k(&clip_pcm);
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

        let mut pcm: Vec<f32> = (0..VOICE_FRAME_SAMPLES)
            .map(|i| {
                (2.0 * std::f32::consts::PI * 440.0 * i as f32 / VOICE_SAMPLE_RATE as f32).sin()
                    * 0.4
            })
            .collect();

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

    #[test]
    fn stereo_384kbps_opus_and_soundboard_mix_roundtrip() {
        let mut stereo = Vec::with_capacity(VOICE_STEREO_SAMPLES);
        for i in 0..VOICE_FRAME_SAMPLES {
            let l = (2.0 * std::f32::consts::PI * 440.0 * i as f32 / VOICE_SAMPLE_RATE as f32).sin() * 0.4;
            let r = (2.0 * std::f32::consts::PI * 660.0 * i as f32 / VOICE_SAMPLE_RATE as f32).sin() * 0.4;
            stereo.push(l);
            stereo.push(r);
        }
        let opus = encode_opus_stereo_frame(&stereo, 384).expect("encode 384k stereo");
        assert!(opus.len() > 20 && opus.len() < 4000);
        let decoded = decode_opus_stereo_frame(&opus).expect("decode stereo");
        assert_eq!(decoded.len(), VOICE_STEREO_SAMPLES);

        let chime = synthesize_entrance_pcm("fanfare");
        assert!(chime.len() > VOICE_STEREO_SAMPLES * 4);
        let wav = crate::clips::encode_pcm_wav(
            &chime.iter().map(|s| (s * 32767.0) as i16).collect::<Vec<_>>(),
            VOICE_SAMPLE_RATE,
            2,
        );
        let (redecoded, dur_ms) = decode_audio_to_stereo_48k(&wav).expect("decode wav soundboard");
        assert!(!redecoded.is_empty());
        assert!(dur_ms > 200);
    }
}
