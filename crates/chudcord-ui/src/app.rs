use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chudcord_core::{
    config::AppConfig,
    crypto::{derive_dm_key, seal_space_key_for_member, SpaceKey},
    events::{EventPayload, Hlc, SyncEvent},
    identity::{LocalIdentity, UserId},
    model::{
        AttachmentRef, BlobHash, Channel, ChannelId, ChannelKind, ChatMessage, FriendTicket,
        InviteTicket, Member, MessageId, PeerHint, PresenceStatus, Role, Space, SpaceId,
        SpaceMemberProfile, UserProfile,
    },
    theme::{ChudTheme, MessageDensity},
};
use chudcord_media::{
    AudioDeviceInfo, CapturedThumbnail, DecodedVideoFrame, H264VideoDecoder, ScreenShareEngine,
    SoundCue, SoundPlayer, StreamOutboundPacket, VideoPreset, VoiceEngine, VoiceSettingsSnapshot,
};
use chudcord_net::{NetEvent, NetNode, VoiceParticipantState};
use chudcord_storage::{AppPaths, BlobStore, ConfigStore, Database, IdentityStore, ThemeStore};
use iced::{
    clipboard, keyboard, time,
    widget::{image, markdown},
    window, Subscription, Task, Theme,
};

use crate::{
    desktop::{DesktopBridge, DesktopEvent},
    palette::Palette,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveScreen {
    Chat,
    VoiceStage,
    Settings(SettingsTab),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    Profile,
    Appearance,
    VoiceVideo,
    Keybinds,
    NetworkPrivacy,
    StorageIdentity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpaceModalTab {
    CreateSpace,
    JoinInvite,
    AddFriendDm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharePickerTab {
    Screens,
    Windows,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundField {
    Message,
    Mention,
    VoiceJoin,
    VoiceLeave,
    Mute,
    Deafen,
}

#[derive(Debug, Clone, Copy)]
pub enum ThemeColorField {
    BgRail,
    BgSidebar,
    BgChat,
    BgSurface,
    Accent,
    TextPrimary,
    TextSecondary,
    Border,
}

#[derive(Debug, Clone, Copy)]
pub enum KeybindField {
    ToggleMute,
    ToggleDeafen,
    PushToTalk,
    QuickSwitcher,
    SearchMessages,
}

#[derive(Debug, Clone)]
pub enum ActiveOverlay {
    SpaceModal(SpaceModalTab),
    SharePicker(SharePickerTab),
    SpaceSettings,
    QuickSwitcher,
    ProfilePopout(UserId),
    ImageLightbox { hash: BlobHash, filename: String },
}

#[derive(Debug, Clone)]
pub enum Message {
    // Lifecycle & ticks
    NetReady(Result<NetNode, String>),
    NetEventReceived(NetEvent),
    DesktopEventReceived(DesktopEvent),
    MediaTick,
    KeyboardEvent(keyboard::Event),
    TriggerManualSync,

    // Navigation & overlays
    SelectSpace(SpaceId),
    SelectChannel(ChannelId),
    OpenVoiceStage,
    ToggleMemberList,
    OpenSettings(SettingsTab),
    CloseSettings,
    OpenOverlay(ActiveOverlay),
    CloseOverlay,
    ToggleNewChannelForm,
    ToggleEmojiPicker(Option<MessageId>),
    QuickSwitcherQueryChanged(String),

    // Space, Channel & Moderation actions
    NewSpaceNameChanged(String),
    NewSpaceDescChanged(String),
    CreateSpaceSubmit,
    InviteInputChanged(String),
    JoinInviteSubmit,
    CopyActiveInvite,
    FriendTicketInputChanged(String),
    AddFriendDmSubmit,
    CopyMyFriendCode,
    NewChannelNameChanged(String),
    NewChannelKindSelected(ChannelKind),
    CreateChannelSubmit,
    DeleteChannel(ChannelId),
    SpaceEditNameChanged(String),
    SpaceEditDescChanged(String),
    PickSpaceIcon,
    SpaceIconPicked(Option<PathBuf>),
    SaveSpaceSettings,
    SetMemberRole(UserId, Role),
    KickMember(UserId),

    // Chat actions
    ComposerChanged(String),
    SendMessage,
    InsertComposerEmoji(String),
    StartReply(MessageId),
    CancelReply,
    StartEdit(MessageId, String),
    CancelEdit,
    DeleteMessage(MessageId),
    ToggleReaction(MessageId, String),
    PickAttachment,
    AttachmentPicked(Option<PathBuf>),
    RemovePendingAttachment(usize),
    FetchAttachmentBlob(BlobHash),
    MarkdownLinkClicked(markdown::Uri),
    SearchQueryChanged(String),
    ClearSearch,

    // Voice & Screen Share
    JoinVoiceChannel(ChannelId),
    LeaveVoiceChannel,
    ToggleSelfMute,
    ToggleSelfDeafen,
    SetPeerVolume(UserId, f32),
    TogglePeerMute(UserId),
    StreamVolumeChanged(f32),
    ToggleMicTest,
    RefreshAudioDevices,
    SelectInputDevice(AudioDeviceInfo),
    SelectOutputDevice(AudioDeviceInfo),

    // Screen Share "Go Live"
    OpenSharePicker,
    ShareSourcesLoaded(Vec<CapturedThumbnail>),
    SelectShareSource(String),
    StartScreenShare,
    StopScreenShare,
    WatchRemoteStream(UserId),
    StopWatchingStream,
    ToggleStreamFullscreen,

    // Profile editing
    ProfileDisplayNameChanged(String),
    ProfileHandleChanged(String),
    ProfilePronounsChanged(String),
    ProfileBioChanged(String),
    ProfileStatusTextChanged(String),
    ProfileStatusEmojiChanged(String),
    ProfileBannerColorChanged(String),
    ProfileAccentPrimaryChanged(String),
    ProfileAccentSecondaryChanged(String),
    ProfilePresenceSelected(PresenceStatus),
    SpaceNicknameChanged(String),
    PickAvatarFile,
    AvatarFilePicked(Option<PathBuf>),
    PickBannerFile,
    BannerFilePicked(Option<PathBuf>),
    SaveProfile,

    // Theme & Appearance customization
    SelectThemePreset(String),
    SetDensity(MessageDensity),
    ThemeColorEdited(ThemeColorField, String),
    ThemeRadiusChanged(f32),
    ThemeBaseSizeChanged(f32),
    ThemeSidebarWidthChanged(f32),
    ThemeCustomNameChanged(String),
    SaveCustomTheme,
    ImportThemeFile,
    ThemeFileImported(Result<ChudTheme, String>),
    ExportActiveTheme,
    PickSoundCueFile(SoundField),
    SoundCuePicked(SoundField, Option<PathBuf>),
    ClearSoundCueFile(SoundField),
    TestSoundCue(SoundCue),

    // Voice/Video, Keybinds, Network, Storage & Identity settings
    ToggleRnnoise(bool),
    TogglePushToTalk(bool),
    InputVolumeChanged(f32),
    OutputVolumeChanged(f32),
    VadThresholdChanged(f32),
    ToggleHardwareEncoding(bool),
    ToggleCaptureSystemAudio(bool),
    SelectVideoHeight(u32),
    SelectVideoFps(u32),
    KeybindChanged(KeybindField, String),
    ToggleRelayOnlyPrivacy(bool),
    UploadCapChanged(String),
    DownloadCapChanged(String),
    MaxCacheMbChanged(String),
    AutoDownloadMbChanged(String),
    ClearBlobCache,
    ToggleMinimizeToTray(bool),
    ToggleStartOnBoot(bool),
    ToggleDesktopNotifications(bool),
    ToggleCustomSounds(bool),
    ToggleRevealRecoveryPhrase,
    CopyRecoveryPhrase,
    BackupPassphraseChanged(String),
    ExportEncryptedBackup,
    RestorePhraseChanged(String),
    RestoreFromPhraseSubmit,
    RestoreBackupInputChanged(String),
    RestoreBackupPassChanged(String),
    RestoreFromBackupSubmit,

    DismissToast,
    NoOp,
}

pub struct ChudCordApp {
    pub paths: AppPaths,
    pub db: Database,
    pub blobs: BlobStore,
    pub identity: LocalIdentity,
    pub config: AppConfig,
    pub themes: Vec<ChudTheme>,
    pub active_theme: ChudTheme,
    pub net: Option<NetNode>,
    pub net_status: String,
    pub is_online: bool,
    pub relay_url: Option<String>,

    // Live Media & Desktop Engines
    pub voice_engine: Arc<VoiceEngine>,
    pub screen_engine: Arc<ScreenShareEngine>,
    pub sound_player: SoundPlayer,
    pub desktop: Arc<DesktopBridge>,
    pub remote_video_decoders: Arc<Mutex<HashMap<UserId, H264VideoDecoder>>>,

    // Materialized Space/Channel/Message state
    pub spaces: Vec<Space>,
    pub active_space_id: Option<SpaceId>,
    pub channels: Vec<Channel>,
    pub active_channel_id: Option<ChannelId>,
    pub members: Vec<Member>,
    pub messages: Vec<ChatMessage>,
    pub markdown_cache: HashMap<MessageId, Vec<markdown::Item>>,
    pub image_cache: HashMap<BlobHash, image::Handle>,
    pub fetching_blobs: HashSet<BlobHash>,
    pub profiles: BTreeMap<UserId, UserProfile>,
    pub unread_channels: HashSet<ChannelId>,
    pub unread_spaces: HashSet<SpaceId>,
    pub typing_peers: HashMap<(ChannelId, UserId), Instant>,
    pub last_typing_sent: Instant,

    // Audio devices & live Voice/Screen-Share UI state
    pub input_devices: Vec<AudioDeviceInfo>,
    pub output_devices: Vec<AudioDeviceInfo>,
    pub active_voice_space: Option<SpaceId>,
    pub active_voice_channel: Option<ChannelId>,
    pub voice_participants: HashMap<UserId, VoiceParticipantState>,
    pub self_muted: bool,
    pub self_deafened: bool,
    pub self_speaking: bool,
    pub speaking_peers: HashSet<UserId>,
    pub mic_db: f32,
    pub mic_test_active: bool,
    pub stream_volume: f32,

    // Screen Share state
    pub share_sources: Vec<CapturedThumbnail>,
    pub share_thumbnails: HashMap<String, image::Handle>,
    pub selected_share_source: Option<String>,
    pub is_sharing_screen: bool,
    pub my_stream_title: Option<String>,
    pub watching_broadcaster: Option<UserId>,
    pub active_video_frame: Option<(image::Handle, DecodedVideoFrame)>,
    pub watching_hop_count: u8,
    pub my_stream_viewers: usize,
    pub my_stream_relay_active: bool,
    pub stream_fullscreen: bool,

    // Navigation & Overlays
    pub screen: ActiveScreen,
    pub overlay: Option<ActiveOverlay>,
    pub show_new_channel_form: bool,
    pub emoji_picker_target: Option<Option<MessageId>>, // Some(None) = composer, Some(Some(id)) = reaction
    pub quick_switcher_query: String,
    pub toast: Option<String>,

    // Chat inputs
    pub composer_text: String,
    pub replying_to: Option<MessageId>,
    pub editing_message_id: Option<MessageId>,
    pub pending_attachments: Vec<AttachmentRef>,
    pub search_query: String,
    pub search_results: Vec<ChatMessage>,

    // Modal form drafts
    pub new_space_name: String,
    pub new_space_desc: String,
    pub space_edit_name: String,
    pub space_edit_desc: String,
    pub space_edit_icon: Option<BlobHash>,
    pub invite_input: String,
    pub friend_ticket_input: String,
    pub new_channel_name: String,
    pub new_channel_kind: ChannelKind,

    // Profile, Theme & Identity drafts
    pub profile_draft: UserProfile,
    pub space_nickname_draft: String,
    pub custom_theme_name: String,
    pub reveal_recovery_phrase: bool,
    pub backup_passphrase: String,
    pub restore_phrase_input: String,
    pub restore_backup_input: String,
    pub restore_backup_pass: String,
    pub blob_cache_bytes: u64,
}

impl ChudCordApp {
    pub fn new() -> (Self, Task<Message>) {
        let paths = AppPaths::default_system().expect("failed to resolve ChudCord data dir");
        let db = Database::open(&paths.db_path()).expect("failed to open SQLite database");
        let blobs = BlobStore::open(paths.blobs_dir()).expect("failed to open blob store");
        let identity =
            IdentityStore::load_or_create(&paths.identity_path()).expect("failed to load identity");
        let config =
            ConfigStore::load_or_default(&paths.config_path()).expect("failed to load config");
        let theme_store = ThemeStore::open(paths.themes_dir()).expect("failed to open themes");
        let themes = theme_store.load_all();
        let active_theme = themes
            .iter()
            .find(|t| t.name == config.active_theme)
            .cloned()
            .unwrap_or_else(ChudTheme::chud_dark);

        let mut profiles = db.list_profiles().unwrap_or_default();
        let my_profile = profiles
            .entry(identity.user_id())
            .or_insert_with(|| {
                let mut p = UserProfile::default_for(identity.user_id());
                p.updated_at_ms = chrono::Utc::now().timestamp_millis();
                let _ = db.upsert_profile_local(&p);
                p
            })
            .clone();

        let mut spaces = db.list_spaces().unwrap_or_default();
        if spaces.is_empty() {
            let space_id = SpaceId::new();
            let text_ch = ChannelId::new();
            let voice_ch = ChannelId::new();
            let key = SpaceKey::generate(1);
            let _ = db.save_space_key(&space_id, &key);
            if let Ok(ev) = SyncEvent::create_signed(
                &identity,
                space_id.clone(),
                Hlc::now(),
                EventPayload::SpaceCreated {
                    name: "ChudCord HQ".into(),
                    description: "Serverless P2P Voice, Screen Sharing & Chat".into(),
                    is_dm: false,
                    dm_peer_id: None,
                    default_text_channel_id: text_ch.clone(),
                    default_voice_channel_id: Some(voice_ch),
                },
            ) {
                let _ = db.apply_event(&ev);
            }
            if let Ok(welcome) = SyncEvent::create_signed(
                &identity,
                space_id.clone(),
                Hlc::tick(db.last_hlc(&space_id).ok().flatten()),
                EventPayload::MessagePosted {
                    message_id: MessageId::new(),
                    channel_id: text_ch,
                    content: "Welcome to **ChudCord**! Zero self-hosted servers — pure Rust, `iced` GPU UI, **Iroh QUIC P2P**, live **Opus + RNNoise** voice chat, and **H.264** screen sharing.\n\n- Click **Invite** in the sidebar to share an encrypted `chudcord://invite/...` ticket\n- Click **Lounge** under Voice Channels to hop into live P2P voice & **Go Live** screen sharing\n- Press `Ctrl+K` for Quick Switcher, or open **Settings** to customize themes & your free Nitro-grade profile!".into(),
                    reply_to: None,
                    attachments: vec![],
                },
            ) {
                let _ = db.apply_event(&welcome);
            }
            spaces = db.list_spaces().unwrap_or_default();
        }

        let voice_engine = Arc::new(VoiceEngine::new());
        voice_engine.update_settings(VoiceSettingsSnapshot {
            input_device: config.audio.input_device.clone(),
            output_device: config.audio.output_device.clone(),
            input_volume: config.audio.input_volume,
            output_volume: config.audio.output_volume,
            stream_volume: 0.85,
            vad_threshold_db: config.audio.vad_threshold_db,
            push_to_talk: config.audio.push_to_talk,
            rnnoise_enabled: config.audio.rnnoise_enabled,
        });

        let input_devices = VoiceEngine::list_input_devices_static();
        let output_devices = VoiceEngine::list_output_devices_static();
        let desktop = Arc::new(DesktopBridge::start(config.keybinds.clone()));
        let blob_cache_bytes = blobs.total_size_bytes().unwrap_or(0);

        let mut app = Self {
            paths,
            db: db.clone(),
            blobs: blobs.clone(),
            identity: identity.clone(),
            config: config.clone(),
            themes,
            active_theme: active_theme.clone(),
            net: None,
            net_status: "Starting P2P...".into(),
            is_online: false,
            relay_url: None,
            voice_engine,
            screen_engine: Arc::new(ScreenShareEngine::new()),
            sound_player: SoundPlayer::new(),
            desktop,
            remote_video_decoders: Arc::new(Mutex::new(HashMap::new())),
            spaces,
            active_space_id: None,
            channels: Vec::new(),
            active_channel_id: None,
            members: Vec::new(),
            messages: Vec::new(),
            markdown_cache: HashMap::new(),
            image_cache: HashMap::new(),
            fetching_blobs: HashSet::new(),
            profiles,
            unread_channels: HashSet::new(),
            unread_spaces: HashSet::new(),
            typing_peers: HashMap::new(),
            last_typing_sent: Instant::now() - Duration::from_secs(10),
            input_devices,
            output_devices,
            active_voice_space: None,
            active_voice_channel: None,
            voice_participants: HashMap::new(),
            self_muted: false,
            self_deafened: false,
            self_speaking: false,
            speaking_peers: HashSet::new(),
            mic_db: -90.0,
            mic_test_active: false,
            stream_volume: 0.85,
            share_sources: Vec::new(),
            share_thumbnails: HashMap::new(),
            selected_share_source: None,
            is_sharing_screen: false,
            my_stream_title: None,
            watching_broadcaster: None,
            active_video_frame: None,
            watching_hop_count: 1,
            my_stream_viewers: 0,
            my_stream_relay_active: false,
            stream_fullscreen: false,
            screen: ActiveScreen::Chat,
            overlay: None,
            show_new_channel_form: false,
            emoji_picker_target: None,
            quick_switcher_query: String::new(),
            toast: None,
            composer_text: String::new(),
            replying_to: None,
            editing_message_id: None,
            pending_attachments: Vec::new(),
            search_query: String::new(),
            search_results: Vec::new(),
            new_space_name: String::new(),
            new_space_desc: String::new(),
            space_edit_name: String::new(),
            space_edit_desc: String::new(),
            space_edit_icon: None,
            invite_input: String::new(),
            friend_ticket_input: String::new(),
            new_channel_name: String::new(),
            new_channel_kind: ChannelKind::Text,
            profile_draft: my_profile,
            space_nickname_draft: String::new(),
            custom_theme_name: format!("{} Custom", active_theme.name),
            reveal_recovery_phrase: false,
            backup_passphrase: String::new(),
            restore_phrase_input: String::new(),
            restore_backup_input: String::new(),
            restore_backup_pass: String::new(),
            blob_cache_bytes,
        };

        let mut init_tasks = vec![];
        if let Some(first) = app.spaces.first().cloned() {
            init_tasks.push(app.select_space_internal(first.id));
        }

        let relay_only = config.network.relay_only_ip_privacy;
        let boot_net = Task::perform(
            async move {
                NetNode::start(&identity, db, blobs, relay_only)
                    .await
                    .map_err(|e| e.to_string())
            },
            Message::NetReady,
        );
        init_tasks.push(boot_net);

        (app, Task::batch(init_tasks))
    }

    pub fn title(&self) -> String {
        match self.active_space() {
            Some(sp) => format!("ChudCord — {}", sp.name),
            None => "ChudCord".into(),
        }
    }

    pub fn theme(&self) -> Theme {
        self.palette().to_iced_theme(&self.active_theme.name)
    }

    pub fn palette(&self) -> Palette {
        Palette::from_theme(&self.active_theme)
    }

    pub fn active_space(&self) -> Option<&Space> {
        let id = self.active_space_id.as_ref()?;
        self.spaces.iter().find(|s| &s.id == id)
    }

    pub fn active_channel(&self) -> Option<&Channel> {
        let id = self.active_channel_id.as_ref()?;
        self.channels.iter().find(|c| &c.id == id)
    }

    pub fn my_role_in_active_space(&self) -> Role {
        let me = self.identity.user_id();
        if self.active_space().map_or(false, |s| s.owner_id == me) {
            return Role::Owner;
        }
        self.members
            .iter()
            .find(|m| m.user_id == me)
            .map(|m| m.role)
            .unwrap_or(Role::Member)
    }

    pub fn display_name_for(&self, user_id: UserId) -> String {
        if let Some(m) = self.members.iter().find(|m| m.user_id == user_id) {
            if let Some(ref nick) = m.nickname {
                if !nick.trim().is_empty() {
                    return nick.clone();
                }
            }
        }
        if let Some(p) = self.profiles.get(&user_id) {
            if !p.display_name.trim().is_empty() {
                return p.display_name.clone();
            }
        }
        format!("User-{}", user_id.short_id())
    }

    pub fn initials_for(&self, name: &str) -> String {
        let chars: String = name
            .split_whitespace()
            .take(2)
            .filter_map(|w| w.chars().next())
            .collect::<String>()
            .to_uppercase();
        if chars.is_empty() {
            "C".into()
        } else {
            chars
        }
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![
            keyboard::listen().map(Message::KeyboardEvent),
            // Media UI tick: ~20Hz when streaming/in voice/testing mic, ~2Hz otherwise (ultra-low idle CPU!).
            time::every(if self.is_sharing_screen
                || self.watching_broadcaster.is_some()
                || self.active_voice_channel.is_some()
                || self.mic_test_active
            {
                Duration::from_millis(45)
            } else {
                Duration::from_millis(500)
            })
            .map(|_| Message::MediaTick),
        ];

        // Desktop hotkeys & system tray events subscription.
        #[derive(Clone)]
        struct DesktopSub(Arc<DesktopBridge>);
        impl std::hash::Hash for DesktopSub {
            fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
                "chudcord-desktop-bridge".hash(state);
            }
        }
        fn desktop_stream(sub: &DesktopSub) -> iced::futures::stream::BoxStream<'static, Message> {
            let rx = sub.0.subscribe();
            let s = iced::futures::stream::unfold(rx, |mut rx| async move {
                loop {
                    match rx.recv().await {
                        Ok(ev) => return Some((Message::DesktopEventReceived(ev), rx)),
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => return None,
                    }
                }
            });
            Box::pin(s)
        }
        subs.push(Subscription::run_with(
            DesktopSub(self.desktop.clone()),
            desktop_stream,
        ));

        // Iroh P2P network event stream.
        if let Some(node) = self.net.clone() {
            #[derive(Clone)]
            struct NetSub(NetNode);
            impl std::hash::Hash for NetSub {
                fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
                    self.0.endpoint_id_string().hash(state);
                }
            }
            fn net_stream(sub: &NetSub) -> iced::futures::stream::BoxStream<'static, Message> {
                let rx = sub.0.subscribe();
                let s = iced::futures::stream::unfold(rx, |mut rx| async move {
                    loop {
                        match rx.recv().await {
                            Ok(ev) => return Some((Message::NetEventReceived(ev), rx)),
                            Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                            Err(tokio::sync::broadcast::error::RecvError::Closed) => return None,
                        }
                    }
                });
                Box::pin(s)
            }
            subs.push(Subscription::run_with(NetSub(node), net_stream));
        }

        Subscription::batch(subs)
    }

    fn reload_all(&mut self) -> Task<Message> {
        self.spaces = self.db.list_spaces().unwrap_or_default();
        self.profiles = self.db.list_profiles().unwrap_or_default();
        self.blob_cache_bytes = self.blobs.total_size_bytes().unwrap_or(0);

        let mut fetch_tasks = Vec::new();
        // Hydrate cached profile avatars & banners (and auto-fetch missing ones P2P).
        let space_for_fetch = self.active_space_id.clone();
        let profile_hashes: Vec<BlobHash> = self
            .profiles
            .values()
            .flat_map(|p| {
                p.avatar_blob
                    .clone()
                    .into_iter()
                    .chain(p.banner_blob.clone())
            })
            .collect();
        for hash in profile_hashes {
            if let Some(t) = self.ensure_image_loaded(space_for_fetch.as_ref(), &hash, true) {
                fetch_tasks.push(t);
            }
        }
        let space_icons: Vec<(SpaceId, BlobHash)> = self
            .spaces
            .iter()
            .filter_map(|sp| sp.icon_blob.clone().map(|ic| (sp.id.clone(), ic)))
            .collect();
        for (sid, icon) in space_icons {
            if let Some(t) = self.ensure_image_loaded(Some(&sid), &icon, true) {
                fetch_tasks.push(t);
            }
        }

        if let Some(sp_id) = self.active_space_id.clone() {
            self.channels = self.db.list_channels(&sp_id).unwrap_or_default();
            self.members = self.db.list_members(&sp_id).unwrap_or_default();
            if let Some(sp) = self.spaces.iter().find(|s| s.id == sp_id) {
                self.space_edit_name = sp.name.clone();
                self.space_edit_desc = sp.description.clone();
                self.space_edit_icon = sp.icon_blob.clone();
            }
            if self
                .active_channel_id
                .as_ref()
                .map_or(true, |cid| !self.channels.iter().any(|c| &c.id == cid))
            {
                self.active_channel_id = self
                    .channels
                    .iter()
                    .find(|c| c.kind == ChannelKind::Text)
                    .or_else(|| self.channels.first())
                    .map(|c| c.id.clone());
            }
            if let Some(cid) = self.active_channel_id.clone() {
                self.unread_channels.remove(&cid);
                self.messages = self.db.list_messages(&cid, 250).unwrap_or_default();
                self.rebuild_markdown_and_images(&sp_id, &mut fetch_tasks);
            } else {
                self.messages.clear();
            }
            self.space_nickname_draft = self
                .members
                .iter()
                .find(|m| m.user_id == self.identity.user_id())
                .and_then(|m| m.nickname.clone())
                .unwrap_or_default();
            if !self.search_query.trim().is_empty() {
                self.search_results = self
                    .db
                    .search_messages(&sp_id, &self.search_query, 40)
                    .unwrap_or_default();
            }
        }
        Task::batch(fetch_tasks)
    }

    fn rebuild_markdown_and_images(&mut self, space_id: &SpaceId, fetch_tasks: &mut Vec<Task<Message>>) {
        let auto_limit = self.config.storage.auto_download_max_mb as u64 * 1024 * 1024;
        let mut to_load: Vec<(BlobHash, bool)> = Vec::new();
        for msg in &self.messages {
            self.markdown_cache.insert(
                msg.id.clone(),
                markdown::parse(&msg.content).collect(),
            );
            for att in &msg.attachments {
                if att.is_image() {
                    to_load.push((att.hash.clone(), att.size_bytes <= auto_limit));
                }
            }
        }
        for (hash, allow_auto) in to_load {
            if let Some(t) = self.ensure_image_loaded(Some(space_id), &hash, allow_auto) {
                fetch_tasks.push(t);
            }
        }
    }

    fn ensure_image_loaded(
        &mut self,
        space_id: Option<&SpaceId>,
        hash: &BlobHash,
        auto_fetch: bool,
    ) -> Option<Task<Message>> {
        if self.image_cache.contains_key(hash) {
            return None;
        }
        if let Ok(bytes) = self.blobs.get_bytes(hash) {
            self.image_cache
                .insert(hash.clone(), image::Handle::from_bytes(bytes));
            return None;
        }
        if auto_fetch && !self.fetching_blobs.contains(hash) {
            if let (Some(net), Some(sid)) = (self.net.clone(), space_id.cloned()) {
                self.fetching_blobs.insert(hash.clone());
                let h = hash.clone();
                return Some(Task::perform(
                    async move {
                        let _ = net.fetch_blob_from_space(&sid, &h).await;
                    },
                    |_| Message::NoOp,
                ));
            }
        }
        None
    }

    fn select_space_internal(&mut self, space_id: SpaceId) -> Task<Message> {
        self.unread_spaces.remove(&space_id);
        self.active_space_id = Some(space_id);
        self.active_channel_id = None;
        self.replying_to = None;
        self.editing_message_id = None;
        self.emoji_picker_target = None;
        self.search_query.clear();
        self.search_results.clear();
        self.reload_all()
    }

    fn emit_and_broadcast(&mut self, space_id: SpaceId, payload: EventPayload) -> Task<Message> {
        let last = self.db.last_hlc(&space_id).ok().flatten();
        let hlc = Hlc::tick(last);
        match SyncEvent::create_signed(&self.identity, space_id.clone(), hlc, payload) {
            Ok(ev) => {
                if let Err(e) = self.db.apply_event(&ev) {
                    self.toast = Some(format!("Storage error: {e}"));
                    return Task::none();
                }
                let reload_task = self.reload_all();
                if let Some(net) = self.net.clone() {
                    let net_task = Task::perform(
                        async move {
                            let _ = net.broadcast_event(&space_id, &ev).await;
                        },
                        |_| Message::NoOp,
                    );
                    return Task::batch([reload_task, net_task]);
                }
                reload_task
            }
            Err(e) => {
                self.toast = Some(format!("Sign error: {e}"));
                Task::none()
            }
        }
    }

    fn sync_voice_settings_to_engine(&self) {
        self.voice_engine.update_settings(VoiceSettingsSnapshot {
            input_device: self.config.audio.input_device.clone(),
            output_device: self.config.audio.output_device.clone(),
            input_volume: self.config.audio.input_volume,
            output_volume: self.config.audio.output_volume,
            stream_volume: self.stream_volume,
            vad_threshold_db: self.config.audio.vad_threshold_db,
            push_to_talk: self.config.audio.push_to_talk,
            rnnoise_enabled: self.config.audio.rnnoise_enabled,
        });
    }

    fn broadcast_my_voice_presence(&self) -> Task<Message> {
        let (Some(net), Some(space_id)) = (
            self.net.clone(),
            self.active_voice_space
                .clone()
                .or_else(|| self.active_space_id.clone()),
        ) else {
            return Task::none();
        };
        let state = VoiceParticipantState {
            space_id,
            channel_id: self.active_voice_channel.clone(),
            user_id: self.identity.user_id(),
            muted: self.self_muted,
            deafened: self.self_deafened,
            sharing_screen: self.is_sharing_screen,
            stream_title: self.my_stream_title.clone(),
            peer_hint: net.local_peer_hint(),
        };
        Task::perform(
            async move {
                net.broadcast_voice_presence(state).await;
            },
            |_| Message::NoOp,
        )
    }

    fn save_config(&mut self) {
        if let Err(e) = ConfigStore::save(&self.paths.config_path(), &self.config) {
            self.toast = Some(format!("Failed to save config: {e}"));
        }
    }

    fn play_cue(&self, cue: SoundCue) {
        self.sound_player.play(
            cue,
            &self.active_theme.sounds,
            self.config.general.custom_sounds_enabled,
        );
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::NoOp => Task::none(),
            Message::NetReady(Ok(node)) => {
                self.net_status = format!("P2P Ready • {}", &node.endpoint_id_string()[..8]);
                self.is_online = true;
                self.net = Some(node);
                self.reload_all()
            }
            Message::NetReady(Err(err)) => {
                self.net_status = "Local Mode".into();
                self.is_online = false;
                self.toast = Some(format!("P2P start warning: {err}"));
                Task::none()
            }
            Message::NetEventReceived(ev) => match ev {
                NetEvent::NodeOnline {
                    endpoint_id,
                    relay_url,
                } => {
                    self.relay_url = relay_url;
                    self.is_online = true;
                    self.net_status = format!(
                        "P2P Online • {}",
                        &endpoint_id[..8.min(endpoint_id.len())]
                    );
                    Task::none()
                }
                NetEvent::SpaceSynced {
                    space_id,
                    new_events,
                    latest_message_preview,
                } => {
                    if let Some((ch_id, author_id, text_preview)) = latest_message_preview {
                        let same_channel = self.active_channel_id.as_ref() == Some(&ch_id)
                            && self.screen == ActiveScreen::Chat;
                        if !same_channel {
                            self.unread_channels.insert(ch_id);
                            self.unread_spaces.insert(space_id.clone());
                        }
                        self.play_cue(SoundCue::Message);
                        if self.config.general.desktop_notifications {
                            let sender = self.display_name_for(author_id);
                            DesktopBridge::notify_message(
                                format!("ChudCord • {sender}"),
                                text_preview,
                            );
                        }
                    }
                    let _ = new_events;
                    self.reload_all()
                }
                NetEvent::BlobFetched { hash } => {
                    self.fetching_blobs.remove(&hash);
                    if let Ok(bytes) = self.blobs.get_bytes(&hash) {
                        self.image_cache
                            .insert(hash, image::Handle::from_bytes(bytes));
                    }
                    self.blob_cache_bytes = self.blobs.total_size_bytes().unwrap_or(0);
                    Task::none()
                }
                NetEvent::TypingReceived {
                    channel_id,
                    user_id,
                    ..
                } => {
                    if user_id != self.identity.user_id() {
                        self.typing_peers
                            .insert((channel_id, user_id), Instant::now());
                    }
                    Task::none()
                }
                NetEvent::VoicePresenceUpdated(state) => {
                    if state.user_id != self.identity.user_id() {
                        let was_here = self
                            .voice_participants
                            .get(&state.user_id)
                            .and_then(|s| s.channel_id.as_ref())
                            == self.active_voice_channel.as_ref()
                            && self.active_voice_channel.is_some();
                        let now_here = state.channel_id.is_some()
                            && state.channel_id == self.active_voice_channel;
                        if !was_here && now_here {
                            self.play_cue(SoundCue::VoiceJoin);
                        } else if was_here && !now_here {
                            self.play_cue(SoundCue::VoiceLeave);
                        }
                        if state.channel_id.is_some() {
                            self.voice_participants.insert(state.user_id, state);
                        } else {
                            self.voice_participants.remove(&state.user_id);
                            if self.watching_broadcaster == Some(state.user_id) {
                                self.watching_broadcaster = None;
                                self.active_video_frame = None;
                            }
                        }
                    }
                    Task::none()
                }
                NetEvent::VoicePacketReceived(pkt) => {
                    if self
                        .active_voice_channel
                        .as_ref()
                        .map_or(false, |c| c.0 == pkt.channel_id)
                    {
                        self.voice_engine.push_remote_voice(&pkt);
                    }
                    Task::none()
                }
                NetEvent::VideoPacketReceived { packet, hop_count } => {
                    if self.watching_broadcaster == Some(packet.broadcaster) {
                        self.watching_hop_count = hop_count;
                        if let Ok(mut map) = self.remote_video_decoders.lock() {
                            let dec = map
                                .entry(packet.broadcaster)
                                .or_insert_with(H264VideoDecoder::new);
                            if let Some(frame) = dec.decode_packet(&packet) {
                                let handle = image::Handle::from_rgba(
                                    frame.width,
                                    frame.height,
                                    frame.rgba.clone(),
                                );
                                self.active_video_frame = Some((handle, frame));
                            }
                        }
                    }
                    Task::none()
                }
                NetEvent::StreamAudioReceived(pkt) => {
                    if self.watching_broadcaster == Some(pkt.broadcaster) {
                        self.voice_engine.push_stream_audio(&pkt.opus_payload);
                    }
                    Task::none()
                }
                NetEvent::StreamKeyframeRequested => {
                    self.screen_engine.request_keyframe();
                    Task::none()
                }
                NetEvent::RelayViewerCountChanged {
                    viewer_count,
                    is_relay_tree_active,
                } => {
                    self.my_stream_viewers = viewer_count;
                    self.my_stream_relay_active = is_relay_tree_active;
                    Task::none()
                }
                NetEvent::PeerError { context, error } => {
                    self.toast = Some(format!("{context}: {error}"));
                    Task::none()
                }
            },
            Message::DesktopEventReceived(ev) => match ev {
                DesktopEvent::ToggleMuteHotkey => self.update(Message::ToggleSelfMute),
                DesktopEvent::ToggleDeafenHotkey => self.update(Message::ToggleSelfDeafen),
                DesktopEvent::PttStateChanged(down) => {
                    self.voice_engine.set_ptt_pressed(down);
                    Task::none()
                }
                DesktopEvent::TrayShowWindow => {
                    window::oldest().and_then(|id| {
                        Task::batch([
                            window::minimize(id, false),
                            window::gain_focus(id),
                        ])
                    })
                }
                DesktopEvent::TrayQuit => {
                    self.voice_engine.stop();
                    self.screen_engine.stop();
                    iced::exit()
                }
            },
            Message::MediaTick => {
                // Prune expired typing indicators (>4s).
                self.typing_peers
                    .retain(|_, ts| ts.elapsed() < Duration::from_secs(4));

                // Poll live VoiceEngine speaking state and dB meter.
                self.mic_db = self.voice_engine.current_mic_db();
                self.self_speaking = self.voice_engine.is_self_speaking();
                self.speaking_peers = self.voice_engine.speaking_peers().into_iter().collect();

                // Update local preview texture when broadcasting our own screen share (and not watching someone else).
                if self.is_sharing_screen && self.watching_broadcaster.is_none() {
                    if let Some(frame) = self.screen_engine.latest_local_preview() {
                        let handle = image::Handle::from_rgba(
                            frame.width,
                            frame.height,
                            frame.rgba.clone(),
                        );
                        self.active_video_frame = Some((handle, frame));
                    }
                }
                Task::none()
            }
            Message::KeyboardEvent(ev) => {
                if let keyboard::Event::KeyPressed { key, modifiers, .. } = ev {
                    match key {
                        keyboard::Key::Named(keyboard::key::Named::Escape) => {
                            if self.stream_fullscreen {
                                self.stream_fullscreen = false;
                            } else if self.emoji_picker_target.is_some() {
                                self.emoji_picker_target = None;
                            } else if self.overlay.is_some() {
                                self.overlay = None;
                            } else if matches!(self.screen, ActiveScreen::Settings(_)) {
                                self.screen = ActiveScreen::Chat;
                            }
                        }
                        keyboard::Key::Character(ref c)
                            if modifiers.control() && c.eq_ignore_ascii_case("k") =>
                        {
                            self.quick_switcher_query.clear();
                            self.overlay = Some(ActiveOverlay::QuickSwitcher);
                        }
                        _ => {}
                    }
                }
                Task::none()
            }
            Message::TriggerManualSync => {
                if let Some(net) = self.net.clone() {
                    self.toast = Some("Syncing Spaces with peers...".into());
                    return Task::perform(
                        async move {
                            net.sync_all_spaces().await;
                        },
                        |_| Message::DismissToast,
                    );
                }
                Task::none()
            }
            Message::SelectSpace(id) => {
                self.screen = ActiveScreen::Chat;
                self.overlay = None;
                self.select_space_internal(id)
            }
            Message::SelectChannel(id) => {
                self.screen = ActiveScreen::Chat;
                self.active_channel_id = Some(id.clone());
                self.unread_channels.remove(&id);
                self.replying_to = None;
                self.editing_message_id = None;
                self.emoji_picker_target = None;
                self.reload_all()
            }
            Message::OpenVoiceStage => {
                if self.active_voice_channel.is_some() {
                    self.screen = ActiveScreen::VoiceStage;
                }
                Task::none()
            }
            Message::ToggleMemberList => {
                self.config.general.show_member_list = !self.config.general.show_member_list;
                self.save_config();
                Task::none()
            }
            Message::OpenSettings(tab) => {
                self.screen = ActiveScreen::Settings(tab);
                self.overlay = None;
                self.blob_cache_bytes = self.blobs.total_size_bytes().unwrap_or(0);
                Task::none()
            }
            Message::CloseSettings => {
                if self.mic_test_active && self.active_voice_channel.is_none() {
                    self.mic_test_active = false;
                    self.voice_engine.set_mic_test_enabled(false);
                    self.voice_engine.stop();
                }
                self.screen = ActiveScreen::Chat;
                Task::none()
            }
            Message::OpenOverlay(ov) => {
                self.emoji_picker_target = None;
                self.overlay = Some(ov);
                Task::none()
            }
            Message::CloseOverlay => {
                self.overlay = None;
                Task::none()
            }
            Message::ToggleNewChannelForm => {
                self.show_new_channel_form = !self.show_new_channel_form;
                Task::none()
            }
            Message::ToggleEmojiPicker(target) => {
                if self.emoji_picker_target == Some(target.clone()) {
                    self.emoji_picker_target = None;
                } else {
                    self.emoji_picker_target = Some(target);
                }
                Task::none()
            }
            Message::QuickSwitcherQueryChanged(q) => {
                self.quick_switcher_query = q;
                Task::none()
            }
            // Spaces, Channels & Moderation
            Message::NewSpaceNameChanged(s) => {
                self.new_space_name = s;
                Task::none()
            }
            Message::NewSpaceDescChanged(s) => {
                self.new_space_desc = s;
                Task::none()
            }
            Message::CreateSpaceSubmit => {
                let name = self.new_space_name.trim().to_string();
                if name.is_empty() {
                    self.toast = Some("Enter a Space name first".into());
                    return Task::none();
                }
                let desc = self.new_space_desc.trim().to_string();
                let space_id = SpaceId::new();
                let key = SpaceKey::generate(1);
                let _ = self.db.save_space_key(&space_id, &key);
                if let Some(ref net) = self.net {
                    let _ = self.db.upsert_peer_hint(&space_id, &net.local_peer_hint());
                }
                let t1 = self.emit_and_broadcast(
                    space_id.clone(),
                    EventPayload::SpaceCreated {
                        name,
                        description: desc,
                        is_dm: false,
                        dm_peer_id: None,
                        default_text_channel_id: ChannelId::new(),
                        default_voice_channel_id: Some(ChannelId::new()),
                    },
                );
                let t2 = self.emit_and_broadcast(
                    space_id.clone(),
                    EventPayload::ProfileUpdated {
                        profile: self.profile_draft.clone(),
                    },
                );
                self.new_space_name.clear();
                self.new_space_desc.clear();
                self.overlay = None;
                let t3 = self.select_space_internal(space_id);
                self.toast = Some("Space created! Click Invite to copy your P2P ticket.".into());
                Task::batch([t1, t2, t3])
            }
            Message::InviteInputChanged(s) => {
                self.invite_input = s;
                Task::none()
            }
            Message::JoinInviteSubmit => match InviteTicket::decode(&self.invite_input) {
                Ok(ticket) => {
                    let _ = self.db.save_space_key(&ticket.space_id, &ticket.space_key);
                    let _ = self.db.ensure_placeholder_space(
                        &ticket.space_id,
                        &ticket.space_name,
                        ticket.inviter_user_id,
                        false,
                        None,
                        ticket.space_key.epoch,
                    );
                    for hint in &ticket.bootstrap_peers {
                        let _ = self.db.upsert_peer_hint(&ticket.space_id, hint);
                    }
                    let my_hint = self.net.as_ref().map(|n| n.endpoint_id_string());
                    let t1 = self.emit_and_broadcast(
                        ticket.space_id.clone(),
                        EventPayload::MemberJoined {
                            user_id: self.identity.user_id(),
                            role: Role::Member,
                            x25519_public: self.identity.x25519_public(),
                            endpoint_hint: my_hint,
                        },
                    );
                    let t2 = self.emit_and_broadcast(
                        ticket.space_id.clone(),
                        EventPayload::ProfileUpdated {
                            profile: self.profile_draft.clone(),
                        },
                    );
                    self.invite_input.clear();
                    self.overlay = None;
                    let t3 = self.select_space_internal(ticket.space_id.clone());
                    self.toast = Some(format!(
                        "Joined '{}' — syncing encrypted history...",
                        ticket.space_name
                    ));
                    if let Some(net) = self.net.clone() {
                        let peers = ticket.bootstrap_peers;
                        let sid = ticket.space_id;
                        let t4 = Task::perform(
                            async move {
                                for p in peers {
                                    let _ = net.sync_space_with_peer(&sid, &p).await;
                                }
                            },
                            |_| Message::TriggerManualSync,
                        );
                        return Task::batch([t1, t2, t3, t4]);
                    }
                    Task::batch([t1, t2, t3])
                }
                Err(e) => {
                    self.toast = Some(format!("Invalid invite ticket: {e}"));
                    Task::none()
                }
            },
            Message::CopyActiveInvite => {
                let Some(space) = self.active_space().cloned() else {
                    return Task::none();
                };
                if space.is_dm {
                    self.toast = Some("Use Copy My Friend Code for 1:1 DMs".into());
                    return Task::none();
                }
                let Ok(Some(space_key)) = self.db.get_latest_space_key(&space.id) else {
                    self.toast = Some("Missing Space encryption key".into());
                    return Task::none();
                };
                let mut peers = self.db.list_peer_hints(&space.id).unwrap_or_default();
                if let Some(ref net) = self.net {
                    let mine = net.local_peer_hint();
                    if !peers.iter().any(|p| p.endpoint_id == mine.endpoint_id) {
                        peers.insert(0, mine);
                    }
                }
                let ticket = InviteTicket {
                    version: 1,
                    space_id: space.id,
                    space_name: space.name,
                    space_key,
                    inviter_user_id: self.identity.user_id(),
                    bootstrap_peers: peers,
                };
                match ticket.encode() {
                    Ok(code) => {
                        self.toast = Some("Copied chudcord://invite/... ticket to clipboard!".into());
                        clipboard::write(code)
                    }
                    Err(e) => {
                        self.toast = Some(format!("Invite error: {e}"));
                        Task::none()
                    }
                }
            }
            Message::FriendTicketInputChanged(s) => {
                self.friend_ticket_input = s;
                Task::none()
            }
            Message::AddFriendDmSubmit => match FriendTicket::decode(&self.friend_ticket_input) {
                Ok(friend) => {
                    let dm_space_id = SpaceId::for_dm(self.identity.user_id(), friend.user_id);
                    let dm_key =
                        derive_dm_key(&self.identity.x25519_secret, &friend.x25519_public);
                    let _ = self.db.save_space_key(&dm_space_id, &dm_key);
                    let _ = self.db.upsert_peer_hint(&dm_space_id, &friend.peer_hint);
                    let dm_ch = ChannelId(format!("dm-ch:{}", dm_space_id.0));
                    let t1 = self.emit_and_broadcast(
                        dm_space_id.clone(),
                        EventPayload::SpaceCreated {
                            name: format!("DM • {}", friend.display_name),
                            description: "End-to-end encrypted 1:1 P2P chat".into(),
                            is_dm: true,
                            dm_peer_id: Some(friend.user_id),
                            default_text_channel_id: dm_ch,
                            default_voice_channel_id: Some(ChannelId(format!(
                                "dm-vc:{}",
                                dm_space_id.0
                            ))),
                        },
                    );
                    let t2 = self.emit_and_broadcast(
                        dm_space_id.clone(),
                        EventPayload::MemberJoined {
                            user_id: friend.user_id,
                            role: Role::Member,
                            x25519_public: friend.x25519_public,
                            endpoint_hint: Some(friend.peer_hint.endpoint_id.clone()),
                        },
                    );
                    self.friend_ticket_input.clear();
                    self.overlay = None;
                    let t3 = self.select_space_internal(dm_space_id.clone());
                    self.toast = Some(format!("Opened 1:1 DM with {}", friend.display_name));
                    if let Some(net) = self.net.clone() {
                        let hint = friend.peer_hint;
                        let t4 = Task::perform(
                            async move {
                                let _ = net.sync_space_with_peer(&dm_space_id, &hint).await;
                            },
                            |_| Message::NoOp,
                        );
                        return Task::batch([t1, t2, t3, t4]);
                    }
                    Task::batch([t1, t2, t3])
                }
                Err(e) => {
                    self.toast = Some(format!("Invalid friend code: {e}"));
                    Task::none()
                }
            },
            Message::CopyMyFriendCode => {
                let peer_hint = self
                    .net
                    .as_ref()
                    .map(|n| n.local_peer_hint())
                    .unwrap_or(PeerHint {
                        endpoint_id: self.identity.device_id().to_hex(),
                        relay_url: None,
                        direct_addrs: vec![],
                    });
                let ticket = FriendTicket {
                    version: 1,
                    user_id: self.identity.user_id(),
                    display_name: self.profile_draft.display_name.clone(),
                    x25519_public: self.identity.x25519_public(),
                    peer_hint,
                };
                match ticket.encode() {
                    Ok(code) => {
                        self.toast = Some("Copied your chudcord://user/... friend code!".into());
                        clipboard::write(code)
                    }
                    Err(e) => {
                        self.toast = Some(format!("Friend code error: {e}"));
                        Task::none()
                    }
                }
            }
            Message::NewChannelNameChanged(s) => {
                self.new_channel_name = s;
                Task::none()
            }
            Message::NewChannelKindSelected(k) => {
                self.new_channel_kind = k;
                Task::none()
            }
            Message::CreateChannelSubmit => {
                let Some(space_id) = self.active_space_id.clone() else {
                    return Task::none();
                };
                let name = self.new_channel_name.trim().replace(' ', "-").to_lowercase();
                if name.is_empty() {
                    return Task::none();
                }
                let position = self.channels.len() as i32;
                let ch_id = ChannelId::new();
                let kind = self.new_channel_kind;
                let t = self.emit_and_broadcast(
                    space_id,
                    EventPayload::ChannelCreated {
                        channel_id: ch_id.clone(),
                        name,
                        topic: String::new(),
                        kind,
                        position,
                    },
                );
                self.new_channel_name.clear();
                self.show_new_channel_form = false;
                if kind == ChannelKind::Text {
                    self.active_channel_id = Some(ch_id);
                    let r = self.reload_all();
                    return Task::batch([t, r]);
                }
                t
            }
            Message::DeleteChannel(cid) => {
                let Some(space_id) = self.active_space_id.clone() else {
                    return Task::none();
                };
                if !self.my_role_in_active_space().can_manage_channels() {
                    self.toast = Some("Only Owner/Admin can delete channels".into());
                    return Task::none();
                }
                self.emit_and_broadcast(space_id, EventPayload::ChannelDeleted { channel_id: cid })
            }
            Message::SpaceEditNameChanged(s) => {
                self.space_edit_name = s;
                Task::none()
            }
            Message::SpaceEditDescChanged(s) => {
                self.space_edit_desc = s;
                Task::none()
            }
            Message::PickSpaceIcon => Task::perform(
                async {
                    rfd::FileDialog::new()
                        .add_filter("Images", &["png", "jpg", "jpeg", "webp"])
                        .pick_file()
                },
                Message::SpaceIconPicked,
            ),
            Message::SpaceIconPicked(Some(path)) => {
                if let Ok((hash, _)) = self.blobs.put_file(&path) {
                    if let Ok(bytes) = self.blobs.get_bytes(&hash) {
                        self.image_cache
                            .insert(hash.clone(), image::Handle::from_bytes(bytes));
                    }
                    self.space_edit_icon = Some(hash);
                }
                Task::none()
            }
            Message::SpaceIconPicked(None) => Task::none(),
            Message::SaveSpaceSettings => {
                let Some(space_id) = self.active_space_id.clone() else {
                    return Task::none();
                };
                if !self.my_role_in_active_space().can_manage_channels() {
                    self.toast = Some("Only Owner/Admin can edit Space settings".into());
                    return Task::none();
                }
                let name = self.space_edit_name.trim().to_string();
                if name.is_empty() {
                    return Task::none();
                }
                let desc = self.space_edit_desc.trim().to_string();
                let icon = self.space_edit_icon.clone();
                self.overlay = None;
                self.toast = Some("Space settings updated!".into());
                self.emit_and_broadcast(
                    space_id,
                    EventPayload::SpaceUpdated {
                        name,
                        description: desc,
                        icon_blob: icon,
                    },
                )
            }
            Message::SetMemberRole(target, role) => {
                let Some(space_id) = self.active_space_id.clone() else {
                    return Task::none();
                };
                if self.my_role_in_active_space() != Role::Owner {
                    self.toast = Some("Only the Space Owner can change roles".into());
                    return Task::none();
                }
                self.toast = Some(format!("Updated role to {}", role.label()));
                self.emit_and_broadcast(
                    space_id,
                    EventPayload::MemberRoleUpdated {
                        target_user_id: target,
                        role,
                    },
                )
            }
            Message::KickMember(target) => {
                let Some(space_id) = self.active_space_id.clone() else {
                    return Task::none();
                };
                let target_role = self
                    .members
                    .iter()
                    .find(|m| m.user_id == target)
                    .map(|m| m.role)
                    .unwrap_or(Role::Member);
                if !self.my_role_in_active_space().can_kick(target_role) {
                    self.toast = Some("Insufficient permissions to kick this member".into());
                    return Task::none();
                }
                // Kick member AND rotate Space encryption key epoch for all remaining members!
                let kick_task = self.emit_and_broadcast(
                    space_id.clone(),
                    EventPayload::MemberKicked {
                        target_user_id: target,
                    },
                );
                let current_epoch = self
                    .db
                    .get_latest_space_key(&space_id)
                    .ok()
                    .flatten()
                    .map(|k| k.epoch)
                    .unwrap_or(1);
                let next_key = SpaceKey::generate(current_epoch + 1);
                let mut sealed_keys = BTreeMap::new();
                for m in &self.members {
                    if m.user_id == target || m.user_id == self.identity.user_id() {
                        continue;
                    }
                    if let Some(peer_x25519) = m.x25519_public {
                        if let Ok(sealed) = seal_space_key_for_member(
                            &self.identity.x25519_secret,
                            &peer_x25519,
                            &next_key,
                        ) {
                            sealed_keys.insert(m.user_id.to_hex(), sealed);
                        }
                    }
                }
                let rotate_task = self.emit_and_broadcast(
                    space_id.clone(),
                    EventPayload::KeyEpochRotated {
                        new_epoch: next_key.epoch,
                        sealed_keys,
                    },
                );
                let _ = self.db.save_space_key(&space_id, &next_key);
                self.toast = Some(format!(
                    "Member kicked & Space encryption rotated to epoch #{}",
                    next_key.epoch
                ));
                Task::batch([kick_task, rotate_task])
            }
            // Text Chat
            Message::ComposerChanged(s) => {
                self.composer_text = s;
                if !self.composer_text.trim().is_empty()
                    && self.last_typing_sent.elapsed() > Duration::from_secs(2)
                {
                    self.last_typing_sent = Instant::now();
                    if let (Some(net), Some(sid), Some(cid)) = (
                        self.net.clone(),
                        self.active_space_id.clone(),
                        self.active_channel_id.clone(),
                    ) {
                        return Task::perform(
                            async move {
                                net.broadcast_typing(sid, cid).await;
                            },
                            |_| Message::NoOp,
                        );
                    }
                }
                Task::none()
            }
            Message::InsertComposerEmoji(emoji) => {
                match self.emoji_picker_target.take() {
                    Some(Some(msg_id)) => return self.update(Message::ToggleReaction(msg_id, emoji)),
                    _ => self.composer_text.push_str(&emoji),
                }
                Task::none()
            }
            Message::SendMessage => {
                let (Some(space_id), Some(channel_id)) =
                    (self.active_space_id.clone(), self.active_channel_id.clone())
                else {
                    return Task::none();
                };
                let content = self.composer_text.trim().to_string();
                if content.is_empty() && self.pending_attachments.is_empty() {
                    return Task::none();
                }
                if let Some(edit_id) = self.editing_message_id.take() {
                    self.composer_text.clear();
                    return self.emit_and_broadcast(
                        space_id,
                        EventPayload::MessageEdited {
                            message_id: edit_id,
                            new_content: content,
                        },
                    );
                }
                let reply_to = self.replying_to.take();
                let attachments = std::mem::take(&mut self.pending_attachments);
                self.composer_text.clear();
                self.emoji_picker_target = None;
                self.emit_and_broadcast(
                    space_id,
                    EventPayload::MessagePosted {
                        message_id: MessageId::new(),
                        channel_id,
                        content,
                        reply_to,
                        attachments,
                    },
                )
            }
            Message::StartReply(id) => {
                self.replying_to = Some(id);
                self.editing_message_id = None;
                Task::none()
            }
            Message::CancelReply => {
                self.replying_to = None;
                Task::none()
            }
            Message::StartEdit(id, content) => {
                self.editing_message_id = Some(id);
                self.replying_to = None;
                self.composer_text = content;
                Task::none()
            }
            Message::CancelEdit => {
                self.editing_message_id = None;
                self.composer_text.clear();
                Task::none()
            }
            Message::DeleteMessage(id) => {
                let Some(space_id) = self.active_space_id.clone() else {
                    return Task::none();
                };
                self.emit_and_broadcast(space_id, EventPayload::MessageDeleted { message_id: id })
            }
            Message::ToggleReaction(msg_id, emoji) => {
                let Some(space_id) = self.active_space_id.clone() else {
                    return Task::none();
                };
                let me = self.identity.user_id();
                let already = self
                    .messages
                    .iter()
                    .find(|m| m.id == msg_id)
                    .and_then(|m| m.reactions.get(&emoji))
                    .map_or(false, |users| users.contains(&me));
                let payload = if already {
                    EventPayload::ReactionRemoved {
                        message_id: msg_id,
                        emoji,
                    }
                } else {
                    EventPayload::ReactionAdded {
                        message_id: msg_id,
                        emoji,
                    }
                };
                self.emit_and_broadcast(space_id, payload)
            }
            Message::PickAttachment => Task::perform(
                async { rfd::FileDialog::new().pick_file() },
                Message::AttachmentPicked,
            ),
            Message::AttachmentPicked(Some(path)) => {
                match self.blobs.put_file(&path) {
                    Ok((hash, size_bytes)) => {
                        let filename = path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("attachment")
                            .to_string();
                        let mime = guess_mime(&filename).to_string();
                        if mime.starts_with("image/") {
                            if let Ok(bytes) = self.blobs.get_bytes(&hash) {
                                self.image_cache
                                    .insert(hash.clone(), image::Handle::from_bytes(bytes));
                            }
                        }
                        self.pending_attachments.push(AttachmentRef {
                            hash,
                            filename,
                            mime,
                            size_bytes,
                        });
                        self.blob_cache_bytes = self.blobs.total_size_bytes().unwrap_or(0);
                    }
                    Err(e) => self.toast = Some(format!("Attachment error: {e}")),
                }
                Task::none()
            }
            Message::AttachmentPicked(None) => Task::none(),
            Message::RemovePendingAttachment(idx) => {
                if idx < self.pending_attachments.len() {
                    self.pending_attachments.remove(idx);
                }
                Task::none()
            }
            Message::FetchAttachmentBlob(hash) => {
                let (Some(net), Some(space_id)) = (self.net.clone(), self.active_space_id.clone())
                else {
                    return Task::none();
                };
                self.toast = Some("Fetching P2P attachment from peers...".into());
                Task::perform(
                    async move {
                        let _ = net.fetch_blob_from_space(&space_id, &hash).await;
                    },
                    |_| Message::DismissToast,
                )
            }
            Message::MarkdownLinkClicked(uri) => {
                #[cfg(windows)]
                {
                    let _ = std::process::Command::new("cmd")
                        .args(["/C", "start", "", &uri])
                        .spawn();
                }
                Task::none()
            }
            Message::SearchQueryChanged(q) => {
                self.search_query = q;
                if let Some(ref sp_id) = self.active_space_id {
                    self.search_results = self
                        .db
                        .search_messages(sp_id, &self.search_query, 40)
                        .unwrap_or_default();
                }
                Task::none()
            }
            Message::ClearSearch => {
                self.search_query.clear();
                self.search_results.clear();
                Task::none()
            }
            // Live P2P Voice Chat (cpal + Opus + RNNoise over Iroh QUIC datagrams!)
            Message::JoinVoiceChannel(cid) => {
                let Some(space_id) = self.active_space_id.clone() else {
                    return Task::none();
                };
                self.active_voice_space = Some(space_id.clone());
                self.active_voice_channel = Some(cid.clone());
                self.screen = ActiveScreen::VoiceStage;
                self.play_cue(SoundCue::VoiceJoin);
                self.sync_voice_settings_to_engine();

                let net_opt = self.net.clone();
                let db_clone = self.db.clone();
                let sp_clone = space_id.clone();
                let rt_handle = tokio::runtime::Handle::try_current().ok();

                let _ = self.voice_engine.start(
                    self.identity.user_id(),
                    space_id.0.clone(),
                    cid.0.clone(),
                    move |pkt| {
                        if let (Some(ref net), Some(ref rt)) = (&net_opt, &rt_handle) {
                            let peers = db_clone.list_peer_hints(&sp_clone).unwrap_or_default();
                            if !peers.is_empty() {
                                let n = net.clone();
                                let s = sp_clone.clone();
                                rt.spawn(async move {
                                    n.send_voice_packet(&s, &peers, &pkt).await;
                                });
                            }
                        }
                    },
                );

                self.broadcast_my_voice_presence()
            }
            Message::LeaveVoiceChannel => {
                self.play_cue(SoundCue::VoiceLeave);
                self.voice_engine.stop();
                self.screen_engine.stop();
                if let Some(ref net) = self.net {
                    net.clear_broadcaster_viewers();
                }
                let prev_space = self.active_voice_space.take();
                self.active_voice_channel = None;
                self.is_sharing_screen = false;
                self.my_stream_title = None;
                self.watching_broadcaster = None;
                self.active_video_frame = None;
                self.stream_fullscreen = false;
                self.self_speaking = false;
                self.speaking_peers.clear();
                if self.screen == ActiveScreen::VoiceStage {
                    self.screen = ActiveScreen::Chat;
                }
                if let (Some(net), Some(sid)) = (self.net.clone(), prev_space) {
                    let state = VoiceParticipantState {
                        space_id: sid,
                        channel_id: None,
                        user_id: self.identity.user_id(),
                        muted: self.self_muted,
                        deafened: self.self_deafened,
                        sharing_screen: false,
                        stream_title: None,
                        peer_hint: net.local_peer_hint(),
                    };
                    return Task::perform(
                        async move {
                            net.broadcast_voice_presence(state).await;
                        },
                        |_| Message::NoOp,
                    );
                }
                Task::none()
            }
            Message::ToggleSelfMute => {
                self.self_muted = !self.self_muted;
                if !self.self_muted && self.self_deafened {
                    self.self_deafened = false;
                    self.voice_engine.set_deafened(false);
                }
                self.voice_engine.set_muted(self.self_muted);
                self.play_cue(if self.self_muted {
                    SoundCue::Mute
                } else {
                    SoundCue::Unmute
                });
                self.broadcast_my_voice_presence()
            }
            Message::ToggleSelfDeafen => {
                self.self_deafened = !self.self_deafened;
                if self.self_deafened {
                    self.self_muted = true;
                    self.voice_engine.set_muted(true);
                }
                self.voice_engine.set_deafened(self.self_deafened);
                self.play_cue(if self.self_deafened {
                    SoundCue::Deafen
                } else {
                    SoundCue::Undeafen
                });
                self.broadcast_my_voice_presence()
            }
            Message::SetPeerVolume(uid, vol) => {
                self.voice_engine.set_peer_volume(uid, vol);
                Task::none()
            }
            Message::TogglePeerMute(uid) => {
                let cur = self.voice_engine.is_peer_muted(uid);
                self.voice_engine.set_peer_muted(uid, !cur);
                Task::none()
            }
            Message::StreamVolumeChanged(v) => {
                self.stream_volume = v;
                self.sync_voice_settings_to_engine();
                Task::none()
            }
            Message::ToggleMicTest => {
                self.mic_test_active = !self.mic_test_active;
                self.voice_engine.set_mic_test_enabled(self.mic_test_active);
                if self.mic_test_active && !self.voice_engine.is_running() {
                    self.sync_voice_settings_to_engine();
                    let _ = self.voice_engine.start(
                        self.identity.user_id(),
                        "mic-test".into(),
                        "mic-test".into(),
                        |_| {},
                    );
                } else if !self.mic_test_active && self.active_voice_channel.is_none() {
                    self.voice_engine.stop();
                }
                Task::none()
            }
            Message::RefreshAudioDevices => {
                self.input_devices = VoiceEngine::list_input_devices_static();
                self.output_devices = VoiceEngine::list_output_devices_static();
                self.toast = Some("Refreshed system audio devices".into());
                Task::none()
            }
            Message::SelectInputDevice(dev) => {
                self.config.audio.input_device = Some(dev.name);
                self.save_config();
                self.sync_voice_settings_to_engine();
                if let Some(cid) = self.active_voice_channel.clone() {
                    return self.update(Message::JoinVoiceChannel(cid));
                }
                Task::none()
            }
            Message::SelectOutputDevice(dev) => {
                self.config.audio.output_device = Some(dev.name);
                self.save_config();
                self.sync_voice_settings_to_engine();
                if let Some(cid) = self.active_voice_channel.clone() {
                    return self.update(Message::JoinVoiceChannel(cid));
                }
                Task::none()
            }
            // Screen Share "Go Live"
            Message::OpenSharePicker => {
                self.overlay = Some(ActiveOverlay::SharePicker(SharePickerTab::Screens));
                Task::perform(
                    async {
                        tokio::task::spawn_blocking(ScreenShareEngine::list_sources_with_thumbnails)
                            .await
                            .unwrap_or_default()
                    },
                    Message::ShareSourcesLoaded,
                )
            }
            Message::ShareSourcesLoaded(sources) => {
                self.share_thumbnails.clear();
                for s in &sources {
                    self.share_thumbnails.insert(
                        s.info.id.clone(),
                        image::Handle::from_rgba(s.width, s.height, s.rgba.clone()),
                    );
                }
                if self.selected_share_source.is_none() {
                    self.selected_share_source = sources.first().map(|s| s.info.id.clone());
                }
                self.share_sources = sources;
                Task::none()
            }
            Message::SelectShareSource(id) => {
                self.selected_share_source = Some(id);
                Task::none()
            }
            Message::StartScreenShare => {
                let Some(source_id) = self.selected_share_source.clone() else {
                    self.toast = Some("Select a screen or window first".into());
                    return Task::none();
                };
                let space_id = self
                    .active_voice_space
                    .clone()
                    .or_else(|| self.active_space_id.clone())
                    .unwrap_or_default();
                let channel_id = self
                    .active_voice_channel
                    .clone()
                    .unwrap_or_else(ChannelId::new);
                let title = self
                    .share_sources
                    .iter()
                    .find(|s| s.info.id == source_id)
                    .map(|s| s.info.title.clone())
                    .unwrap_or_else(|| "Screen Share".into());

                let preset = VideoPreset::from_height_fps(
                    self.config.video.preferred_height,
                    self.config.video.preferred_fps,
                );
                let net_opt = self.net.clone();
                let sp_clone = space_id.clone();
                let rt_handle = tokio::runtime::Handle::try_current().ok();

                match self.screen_engine.start_share(
                    self.identity.user_id(),
                    space_id.0.clone(),
                    channel_id.0.clone(),
                    source_id,
                    preset,
                    self.config.video.capture_system_audio,
                    move |pkt| {
                        if let (Some(ref net), Some(ref rt)) = (&net_opt, &rt_handle) {
                            let n = net.clone();
                            let s = sp_clone.clone();
                            rt.spawn(async move {
                                match pkt {
                                    StreamOutboundPacket::Video(v) => {
                                        n.broadcast_video_packet(&s, &v).await;
                                    }
                                    StreamOutboundPacket::Audio(a) => {
                                        n.broadcast_stream_audio(&s, &a).await;
                                    }
                                }
                            });
                        }
                    },
                ) {
                    Ok(()) => {
                        self.is_sharing_screen = true;
                        self.my_stream_title = Some(title);
                        self.watching_broadcaster = None;
                        self.overlay = None;
                        self.screen = ActiveScreen::VoiceStage;
                        self.toast = Some("You are LIVE! Friends can click Watch Stream.".into());
                        self.broadcast_my_voice_presence()
                    }
                    Err(e) => {
                        self.toast = Some(format!("Screen share error: {e}"));
                        Task::none()
                    }
                }
            }
            Message::StopScreenShare => {
                self.screen_engine.stop();
                if let Some(ref net) = self.net {
                    net.clear_broadcaster_viewers();
                }
                self.is_sharing_screen = false;
                self.my_stream_title = None;
                self.my_stream_viewers = 0;
                self.my_stream_relay_active = false;
                if self.watching_broadcaster.is_none() {
                    self.active_video_frame = None;
                }
                self.broadcast_my_voice_presence()
            }
            Message::WatchRemoteStream(broadcaster) => {
                let Some(part) = self.voice_participants.get(&broadcaster).cloned() else {
                    return Task::none();
                };
                let prev = self.watching_broadcaster.replace(broadcaster);
                self.active_video_frame = None;
                self.screen = ActiveScreen::VoiceStage;
                let mut tasks = Vec::new();
                if let Some(net) = self.net.clone() {
                    if let Some(old_b) = prev {
                        if old_b != broadcaster {
                            if let Some(old_p) = self.voice_participants.get(&old_b).cloned() {
                                let n = net.clone();
                                tasks.push(Task::perform(
                                    async move {
                                        n.set_watch_stream(
                                            old_p.space_id,
                                            old_p.channel_id.unwrap_or_default(),
                                            old_b,
                                            old_p.peer_hint,
                                            false,
                                        )
                                        .await;
                                    },
                                    |_| Message::NoOp,
                                ));
                            }
                        }
                    }
                    tasks.push(Task::perform(
                        async move {
                            net.set_watch_stream(
                                part.space_id,
                                part.channel_id.unwrap_or_default(),
                                broadcaster,
                                part.peer_hint,
                                true,
                            )
                            .await;
                        },
                        |_| Message::NoOp,
                    ));
                }
                Task::batch(tasks)
            }
            Message::StopWatchingStream => {
                let prev = self.watching_broadcaster.take();
                self.active_video_frame = None;
                self.stream_fullscreen = false;
                if let (Some(net), Some(old_b)) = (self.net.clone(), prev) {
                    if let Some(old_p) = self.voice_participants.get(&old_b).cloned() {
                        return Task::perform(
                            async move {
                                net.set_watch_stream(
                                    old_p.space_id,
                                    old_p.channel_id.unwrap_or_default(),
                                    old_b,
                                    old_p.peer_hint,
                                    false,
                                )
                                .await;
                            },
                            |_| Message::NoOp,
                        );
                    }
                }
                Task::none()
            }
            Message::ToggleStreamFullscreen => {
                self.stream_fullscreen = !self.stream_fullscreen;
                Task::none()
            }
            // Profile customization
            Message::ProfileDisplayNameChanged(s) => {
                self.profile_draft.display_name = s;
                Task::none()
            }
            Message::ProfileHandleChanged(s) => {
                self.profile_draft.handle = s;
                Task::none()
            }
            Message::ProfilePronounsChanged(s) => {
                self.profile_draft.pronouns = s;
                Task::none()
            }
            Message::ProfileBioChanged(s) => {
                self.profile_draft.bio = s;
                Task::none()
            }
            Message::ProfileStatusTextChanged(s) => {
                self.profile_draft.custom_status_text = s;
                Task::none()
            }
            Message::ProfileStatusEmojiChanged(s) => {
                self.profile_draft.custom_status_emoji = s;
                Task::none()
            }
            Message::ProfileBannerColorChanged(s) => {
                self.profile_draft.banner_color = s;
                Task::none()
            }
            Message::ProfileAccentPrimaryChanged(s) => {
                self.profile_draft.accent_primary = s;
                Task::none()
            }
            Message::ProfileAccentSecondaryChanged(s) => {
                self.profile_draft.accent_secondary = s;
                Task::none()
            }
            Message::ProfilePresenceSelected(p) => {
                self.profile_draft.presence = p;
                Task::none()
            }
            Message::SpaceNicknameChanged(s) => {
                self.space_nickname_draft = s;
                Task::none()
            }
            Message::PickAvatarFile => Task::perform(
                async {
                    rfd::FileDialog::new()
                        .add_filter("Images", &["png", "jpg", "jpeg", "webp", "gif"])
                        .pick_file()
                },
                Message::AvatarFilePicked,
            ),
            Message::AvatarFilePicked(Some(path)) => {
                if let Ok((hash, _)) = self.blobs.put_file(&path) {
                    let mime = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .map(guess_mime)
                        .unwrap_or("image/png")
                        .to_string();
                    if let Ok(bytes) = self.blobs.get_bytes(&hash) {
                        self.image_cache
                            .insert(hash.clone(), image::Handle::from_bytes(bytes));
                    }
                    self.profile_draft.avatar_blob = Some(hash);
                    self.profile_draft.avatar_mime = Some(mime);
                    self.toast = Some("Avatar loaded — click Save Profile to sync P2P".into());
                }
                Task::none()
            }
            Message::AvatarFilePicked(None) => Task::none(),
            Message::PickBannerFile => Task::perform(
                async {
                    rfd::FileDialog::new()
                        .add_filter("Images", &["png", "jpg", "jpeg", "webp", "gif"])
                        .pick_file()
                },
                Message::BannerFilePicked,
            ),
            Message::BannerFilePicked(Some(path)) => {
                if let Ok((hash, _)) = self.blobs.put_file(&path) {
                    if let Ok(bytes) = self.blobs.get_bytes(&hash) {
                        self.image_cache
                            .insert(hash.clone(), image::Handle::from_bytes(bytes));
                    }
                    self.profile_draft.banner_blob = Some(hash);
                    self.toast = Some("Banner loaded — click Save Profile to sync P2P".into());
                }
                Task::none()
            }
            Message::BannerFilePicked(None) => Task::none(),
            Message::SaveProfile => {
                self.profile_draft.updated_at_ms = chrono::Utc::now().timestamp_millis();
                let _ = self.db.upsert_profile_local(&self.profile_draft);
                let mut tasks = Vec::new();
                let spaces: Vec<SpaceId> = self.spaces.iter().map(|s| s.id.clone()).collect();
                for sid in spaces {
                    tasks.push(self.emit_and_broadcast(
                        sid,
                        EventPayload::ProfileUpdated {
                            profile: self.profile_draft.clone(),
                        },
                    ));
                }
                if let Some(active_sp) = self.active_space_id.clone() {
                    let nick = self.space_nickname_draft.trim().to_string();
                    tasks.push(self.emit_and_broadcast(
                        active_sp,
                        EventPayload::SpaceMemberProfileUpdated {
                            member_profile: SpaceMemberProfile {
                                nickname: if nick.is_empty() { None } else { Some(nick) },
                                avatar_blob: None,
                                updated_at_ms: chrono::Utc::now().timestamp_millis(),
                            },
                        },
                    ));
                }
                self.toast = Some("Profile saved & broadcast to all Spaces!".into());
                Task::batch(tasks)
            }
            // Appearance, Themes & Audio Cues
            Message::SelectThemePreset(name) => {
                if let Some(found) = self.themes.iter().find(|t| t.name == name).cloned() {
                    self.active_theme = found;
                    self.config.active_theme = name;
                    self.custom_theme_name = format!("{} Custom", self.active_theme.name);
                    self.save_config();
                }
                Task::none()
            }
            Message::SetDensity(density) => {
                self.active_theme.layout.density = density;
                Task::none()
            }
            Message::ThemeColorEdited(field, val) => {
                match field {
                    ThemeColorField::BgRail => self.active_theme.colors.bg_rail = val,
                    ThemeColorField::BgSidebar => self.active_theme.colors.bg_sidebar = val,
                    ThemeColorField::BgChat => self.active_theme.colors.bg_chat = val,
                    ThemeColorField::BgSurface => self.active_theme.colors.bg_surface = val,
                    ThemeColorField::Accent => self.active_theme.colors.accent = val,
                    ThemeColorField::TextPrimary => self.active_theme.colors.text_primary = val,
                    ThemeColorField::TextSecondary => self.active_theme.colors.text_secondary = val,
                    ThemeColorField::Border => self.active_theme.colors.border = val,
                }
                Task::none()
            }
            Message::ThemeRadiusChanged(r) => {
                self.active_theme.layout.border_radius = r;
                Task::none()
            }
            Message::ThemeBaseSizeChanged(sz) => {
                self.active_theme.typography.base_size = sz;
                Task::none()
            }
            Message::ThemeSidebarWidthChanged(w) => {
                self.active_theme.layout.sidebar_width = w;
                Task::none()
            }
            Message::ThemeCustomNameChanged(n) => {
                self.custom_theme_name = n;
                Task::none()
            }
            Message::SaveCustomTheme => {
                let name = self.custom_theme_name.trim().to_string();
                if name.is_empty() {
                    return Task::none();
                }
                self.active_theme.name = name.clone();
                if let Ok(store) = ThemeStore::open(self.paths.themes_dir()) {
                    match store.save_theme(&self.active_theme) {
                        Ok(path) => {
                            self.themes = store.load_all();
                            self.config.active_theme = name;
                            self.save_config();
                            self.toast = Some(format!("Saved theme to {}", path.display()));
                        }
                        Err(e) => self.toast = Some(format!("Theme save error: {e}")),
                    }
                }
                Task::none()
            }
            Message::ImportThemeFile => {
                let themes_dir = self.paths.themes_dir();
                Task::perform(
                    async move {
                        let Some(path) = rfd::FileDialog::new()
                            .add_filter("ChudCord Theme", &["toml"])
                            .pick_file()
                        else {
                            return Err("cancelled".into());
                        };
                        let store = ThemeStore::open(themes_dir).map_err(|e| e.to_string())?;
                        store.import_from_file(&path).map_err(|e| e.to_string())
                    },
                    Message::ThemeFileImported,
                )
            }
            Message::ThemeFileImported(Ok(theme)) => {
                if let Ok(store) = ThemeStore::open(self.paths.themes_dir()) {
                    self.themes = store.load_all();
                }
                self.config.active_theme = theme.name.clone();
                self.active_theme = theme;
                self.save_config();
                self.toast = Some("Imported TOML theme!".into());
                Task::none()
            }
            Message::ThemeFileImported(Err(e)) => {
                if e != "cancelled" {
                    self.toast = Some(format!("Theme import failed: {e}"));
                }
                Task::none()
            }
            Message::ExportActiveTheme => match self.active_theme.to_toml() {
                Ok(toml_str) => {
                    self.toast = Some("Copied active theme TOML to clipboard!".into());
                    clipboard::write(toml_str)
                }
                Err(e) => {
                    self.toast = Some(format!("Export error: {e}"));
                    Task::none()
                }
            },
            Message::PickSoundCueFile(field) => Task::perform(
                async move {
                    let path = rfd::FileDialog::new()
                        .add_filter("Audio", &["wav", "ogg", "mp3", "flac"])
                        .pick_file();
                    (field, path)
                },
                |(f, p)| Message::SoundCuePicked(f, p),
            ),
            Message::SoundCuePicked(field, Some(path)) => {
                let p = path.display().to_string();
                match field {
                    SoundField::Message => self.active_theme.sounds.message_sound = Some(p),
                    SoundField::Mention => self.active_theme.sounds.mention_sound = Some(p),
                    SoundField::VoiceJoin => self.active_theme.sounds.voice_join_sound = Some(p),
                    SoundField::VoiceLeave => self.active_theme.sounds.voice_leave_sound = Some(p),
                    SoundField::Mute => self.active_theme.sounds.mute_sound = Some(p),
                    SoundField::Deafen => self.active_theme.sounds.deafen_sound = Some(p),
                }
                self.toast = Some("Custom audio cue set (Save Theme to persist)".into());
                Task::none()
            }
            Message::SoundCuePicked(_, None) => Task::none(),
            Message::ClearSoundCueFile(field) => {
                match field {
                    SoundField::Message => self.active_theme.sounds.message_sound = None,
                    SoundField::Mention => self.active_theme.sounds.mention_sound = None,
                    SoundField::VoiceJoin => self.active_theme.sounds.voice_join_sound = None,
                    SoundField::VoiceLeave => self.active_theme.sounds.voice_leave_sound = None,
                    SoundField::Mute => self.active_theme.sounds.mute_sound = None,
                    SoundField::Deafen => self.active_theme.sounds.deafen_sound = None,
                }
                Task::none()
            }
            Message::TestSoundCue(cue) => {
                self.play_cue(cue);
                Task::none()
            }
            // Voice/Video, Keybinds, Network, Storage & Identity Settings
            Message::ToggleRnnoise(v) => {
                self.config.audio.rnnoise_enabled = v;
                self.save_config();
                self.sync_voice_settings_to_engine();
                Task::none()
            }
            Message::TogglePushToTalk(v) => {
                self.config.audio.push_to_talk = v;
                self.save_config();
                self.sync_voice_settings_to_engine();
                Task::none()
            }
            Message::InputVolumeChanged(v) => {
                self.config.audio.input_volume = v;
                self.save_config();
                self.sync_voice_settings_to_engine();
                Task::none()
            }
            Message::OutputVolumeChanged(v) => {
                self.config.audio.output_volume = v;
                self.save_config();
                self.sync_voice_settings_to_engine();
                Task::none()
            }
            Message::VadThresholdChanged(db) => {
                self.config.audio.vad_threshold_db = db;
                self.save_config();
                self.sync_voice_settings_to_engine();
                Task::none()
            }
            Message::ToggleHardwareEncoding(v) => {
                self.config.video.hardware_encoding = v;
                self.save_config();
                Task::none()
            }
            Message::ToggleCaptureSystemAudio(v) => {
                self.config.video.capture_system_audio = v;
                self.save_config();
                Task::none()
            }
            Message::SelectVideoHeight(h) => {
                self.config.video.preferred_height = h;
                self.save_config();
                Task::none()
            }
            Message::SelectVideoFps(fps) => {
                self.config.video.preferred_fps = fps;
                self.save_config();
                Task::none()
            }
            Message::KeybindChanged(field, val) => {
                match field {
                    KeybindField::ToggleMute => self.config.keybinds.toggle_mute = val,
                    KeybindField::ToggleDeafen => self.config.keybinds.toggle_deafen = val,
                    KeybindField::PushToTalk => self.config.keybinds.push_to_talk = val,
                    KeybindField::QuickSwitcher => self.config.keybinds.quick_switcher = val,
                    KeybindField::SearchMessages => self.config.keybinds.search_messages = val,
                }
                self.desktop.update_keybinds(self.config.keybinds.clone());
                self.save_config();
                Task::none()
            }
            Message::ToggleRelayOnlyPrivacy(enabled) => {
                self.config.network.relay_only_ip_privacy = enabled;
                if let Some(ref net) = self.net {
                    net.set_relay_only_ip_privacy(enabled);
                }
                self.save_config();
                self.toast = Some(if enabled {
                    "IP Privacy ON: peers will only receive relay hints".into()
                } else {
                    "Direct P2P + relay fallback enabled".into()
                });
                Task::none()
            }
            Message::UploadCapChanged(s) => {
                if let Ok(v) = s.trim().parse::<u32>() {
                    self.config.network.upload_cap_kbps = v;
                    self.save_config();
                }
                Task::none()
            }
            Message::DownloadCapChanged(s) => {
                if let Ok(v) = s.trim().parse::<u32>() {
                    self.config.network.download_cap_kbps = v;
                    self.save_config();
                }
                Task::none()
            }
            Message::MaxCacheMbChanged(s) => {
                if let Ok(v) = s.trim().parse::<u32>() {
                    self.config.storage.max_blob_cache_mb = v;
                    let _ = self.blobs.prune_to_limit(v as u64 * 1024 * 1024);
                    self.blob_cache_bytes = self.blobs.total_size_bytes().unwrap_or(0);
                    self.save_config();
                }
                Task::none()
            }
            Message::AutoDownloadMbChanged(s) => {
                if let Ok(v) = s.trim().parse::<u32>() {
                    self.config.storage.auto_download_max_mb = v;
                    self.save_config();
                }
                Task::none()
            }
            Message::ClearBlobCache => {
                let freed = self.blobs.clear().unwrap_or(0);
                self.image_cache.clear();
                self.blob_cache_bytes = 0;
                self.toast = Some(format!(
                    "Cleared {:.2} MiB from local blob cache",
                    freed as f64 / 1_048_576.0
                ));
                Task::none()
            }
            Message::ToggleMinimizeToTray(v) => {
                self.config.general.minimize_to_tray = v;
                self.save_config();
                Task::none()
            }
            Message::ToggleStartOnBoot(v) => {
                match DesktopBridge::set_start_on_boot(v) {
                    Ok(()) => {
                        self.config.general.start_on_boot = v;
                        self.save_config();
                    }
                    Err(e) => self.toast = Some(format!("Start-on-boot error: {e}")),
                }
                Task::none()
            }
            Message::ToggleDesktopNotifications(v) => {
                self.config.general.desktop_notifications = v;
                self.save_config();
                Task::none()
            }
            Message::ToggleCustomSounds(v) => {
                self.config.general.custom_sounds_enabled = v;
                self.save_config();
                Task::none()
            }
            Message::ToggleRevealRecoveryPhrase => {
                self.reveal_recovery_phrase = !self.reveal_recovery_phrase;
                Task::none()
            }
            Message::CopyRecoveryPhrase => {
                self.toast = Some("Recovery phrase copied — keep it private!".into());
                clipboard::write(self.identity.recovery_phrase())
            }
            Message::BackupPassphraseChanged(s) => {
                self.backup_passphrase = s;
                Task::none()
            }
            Message::ExportEncryptedBackup => {
                match self
                    .identity
                    .export_encrypted_backup(&self.backup_passphrase)
                {
                    Ok(backup) => {
                        self.toast = Some("Encrypted identity backup copied to clipboard!".into());
                        clipboard::write(backup)
                    }
                    Err(e) => {
                        self.toast = Some(format!("Backup error: {e}"));
                        Task::none()
                    }
                }
            }
            Message::RestorePhraseChanged(s) => {
                self.restore_phrase_input = s;
                Task::none()
            }
            Message::RestoreFromPhraseSubmit => {
                let host = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "ChudCord-PC".into());
                match LocalIdentity::from_recovery_phrase(&self.restore_phrase_input, host) {
                    Ok(restored) => {
                        let _ = IdentityStore::save(&self.paths.identity_path(), &restored);
                        self.identity = restored;
                        self.profile_draft.user_id = self.identity.user_id();
                        let _ = self.db.upsert_profile_local(&self.profile_draft);
                        self.restore_phrase_input.clear();
                        self.toast = Some("Identity restored! Restart ChudCord to re-bind Iroh Endpoint.".into());
                    }
                    Err(e) => self.toast = Some(format!("Restore failed: {e}")),
                }
                Task::none()
            }
            Message::RestoreBackupInputChanged(s) => {
                self.restore_backup_input = s;
                Task::none()
            }
            Message::RestoreBackupPassChanged(s) => {
                self.restore_backup_pass = s;
                Task::none()
            }
            Message::RestoreFromBackupSubmit => {
                match LocalIdentity::import_encrypted_backup(
                    &self.restore_backup_input,
                    &self.restore_backup_pass,
                ) {
                    Ok(restored) => {
                        let _ = IdentityStore::save(&self.paths.identity_path(), &restored);
                        self.identity = restored;
                        self.profile_draft.user_id = self.identity.user_id();
                        let _ = self.db.upsert_profile_local(&self.profile_draft);
                        self.restore_backup_input.clear();
                        self.restore_backup_pass.clear();
                        self.toast = Some("Encrypted backup restored! Restart ChudCord to re-bind Iroh Endpoint.".into());
                    }
                    Err(e) => self.toast = Some(format!("Backup restore failed: {e}")),
                }
                Task::none()
            }
            Message::DismissToast => {
                self.toast = None;
                Task::none()
            }
        }
    }
}

fn guess_mime(filename: &str) -> &'static str {
    let lower = filename.to_ascii_lowercase();
    if lower.ends_with(".png") {
        "image/png"
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        "image/jpeg"
    } else if lower.ends_with(".webp") {
        "image/webp"
    } else if lower.ends_with(".gif") {
        "image/gif"
    } else if lower.ends_with(".pdf") {
        "application/pdf"
    } else if lower.ends_with(".txt") || lower.ends_with(".md") {
        "text/plain"
    } else {
        "application/octet-stream"
    }
}
