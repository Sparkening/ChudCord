use std::fs::File;
use std::io::BufReader;
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::time::Duration;

use chudcord_core::theme::ThemeSounds;
use rodio::source::{SineWave, Source};
use rodio::{Decoder, DeviceSinkBuilder, Player};
use tracing::debug;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundCue {
    Message,
    Mention,
    VoiceJoin,
    VoiceLeave,
    Mute,
    Unmute,
    Deafen,
    Undeafen,
}

enum SoundCmd {
    Play {
        cue: SoundCue,
        custom_path: Option<PathBuf>,
    },
}

/// Non-blocking audio cue player using `rodio` 0.23.
/// Plays user-configured `.wav`/`.ogg`/`.mp3` files or falls back to pleasant synthesized chimes.
#[derive(Clone)]
pub struct SoundPlayer {
    tx: Sender<SoundCmd>,
}

impl Default for SoundPlayer {
    fn default() -> Self {
        Self::new()
    }
}

impl SoundPlayer {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel::<SoundCmd>();
        let _ = std::thread::Builder::new()
            .name("chudcord-sound-cues".into())
            .spawn(move || {
                let Ok(sink) = DeviceSinkBuilder::open_default_sink() else {
                    debug!("no default audio output available for sound cues");
                    return;
                };
                while let Ok(SoundCmd::Play { cue, custom_path }) = rx.recv() {
                    if let Some(path) = custom_path {
                        if let Ok(file) = File::open(&path) {
                            if let Ok(source) = Decoder::try_from(BufReader::new(file)) {
                                sink.mixer().add(source);
                                continue;
                            }
                        }
                    }
                    play_builtin_chime(&sink, cue);
                }
            });
        Self { tx }
    }

    pub fn play(&self, cue: SoundCue, sounds: &ThemeSounds, enabled: bool) {
        if !enabled {
            return;
        }
        let custom_path = match cue {
            SoundCue::Message => sounds.message_sound.as_ref().map(PathBuf::from),
            SoundCue::Mention => sounds.mention_sound.as_ref().map(PathBuf::from),
            SoundCue::VoiceJoin => sounds.voice_join_sound.as_ref().map(PathBuf::from),
            SoundCue::VoiceLeave => sounds.voice_leave_sound.as_ref().map(PathBuf::from),
            SoundCue::Mute | SoundCue::Unmute => sounds.mute_sound.as_ref().map(PathBuf::from),
            SoundCue::Deafen | SoundCue::Undeafen => sounds.deafen_sound.as_ref().map(PathBuf::from),
        };
        let _ = self.tx.send(SoundCmd::Play { cue, custom_path });
    }
}

fn play_builtin_chime(sink: &rodio::MixerDeviceSink, cue: SoundCue) {
    let player = Player::connect_new(sink.mixer());
    let tones: &[(f32, u64, f32)] = match cue {
        SoundCue::VoiceJoin => &[(523.25, 70, 0.14), (659.25, 90, 0.14), (783.99, 120, 0.12)],
        SoundCue::VoiceLeave => &[(659.25, 75, 0.13), (493.88, 110, 0.11)],
        SoundCue::Mute => &[(420.0, 55, 0.12), (310.0, 65, 0.10)],
        SoundCue::Unmute => &[(340.0, 50, 0.12), (520.0, 70, 0.12)],
        SoundCue::Deafen => &[(360.0, 65, 0.13), (240.0, 95, 0.11)],
        SoundCue::Undeafen => &[(300.0, 55, 0.12), (480.0, 85, 0.12)],
        SoundCue::Message => &[(587.33, 60, 0.08)],
        SoundCue::Mention => &[(659.25, 65, 0.12), (880.0, 95, 0.12)],
    };
    for &(freq, ms, vol) in tones {
        let wave = SineWave::new(freq)
            .take_duration(Duration::from_millis(ms))
            .fade_in(Duration::from_millis(8))
            .amplify(vol);
        player.append(wave);
    }
    player.detach();
}
