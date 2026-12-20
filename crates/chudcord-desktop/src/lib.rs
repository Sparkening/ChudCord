use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use anyhow::Result;
use base64::{engine::general_purpose::STANDARD as BASE64_STD, Engine};
use chrono::Utc;
use chudcord_core::{
    config::AppConfig,
    crypto::{derive_dm_key, seal_space_key_for_member, SpaceKey},
    events::{EventPayload, Hlc, SyncEvent},
    identity::{LocalIdentity, UserId},
    model::{
        permissions, AttachmentRef, BlobHash, BlobTransferRecord, Channel, ChannelId, ChannelKind,
        ChatMessage, CustomEmoji, CustomSticker, EmojiId, FriendTicket, GuildRole, InviteTicket,
        Member, MessageId, PeerHint, Poll, PollId, PollOption, PresenceStatus, Role, RoleId,
        ServerFolder, SoundboardClip, SoundboardClipId, Space, SpaceId, SpaceMemberProfile,
        StickerId, UserProfile, MAX_MESSAGE_CHARS,
    },
};
use chudcord_media::{
    decode_audio_to_stereo_48k, pack_video_packet_binary, synthesize_entrance_pcm,
    AudioDeviceInfo, CameraDeviceInfo, ClipBuffer, ScreenShareEngine,
    SoundCue, SoundPlayer, StreamOutboundPacket, VideoBackgroundMode, VideoPacket, VideoPreset,
    VoiceEngine, VoiceSettingsSnapshot, WebcamEngine,
};
use chudcord_net::{NetEvent, NetNode, VoiceParticipantState};
use chudcord_storage::{
    blobs::{is_animated_image, sniff_mime},
    AppPaths, BlobStore, ConfigStore, Database, IdentityStore,
};
use iroh::RelayMode;
use serde::{Deserialize, Serialize};
use tauri::{
    http::Response,
    ipc::{Channel as TauriChannel, InvokeResponseBody},
    Emitter, Manager, State,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootstrapState {
    pub user_id: String,
    pub device_id: String,
    pub endpoint_id: String,
    pub profile: UserProfile,
    pub config: AppConfig,
    pub spaces: Vec<Space>,
    pub folders: Vec<ServerFolder>,
    pub profiles: BTreeMap<String, UserProfile>,
    pub live_presences: BTreeMap<String, PresenceStatus>,
    pub known_contacts: Vec<Member>,
    pub custom_emojis: Vec<CustomEmoji>,
    pub custom_stickers: Vec<CustomSticker>,
    pub soundboard_clips: Vec<SoundboardClip>,
    pub active_transfers: Vec<BlobTransferRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpaceSnapshot {
    pub channels: Vec<Channel>,
    pub members: Vec<Member>,
    pub roles: Vec<GuildRole>,
    pub soundboard_clips: Vec<SoundboardClip>,
    pub messages: BTreeMap<String, Vec<ChatMessage>>,
    pub pinned_messages: BTreeMap<String, Vec<ChatMessage>>,
    pub polls: BTreeMap<String, Vec<Poll>>,
    pub my_permissions: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioDevicesList {
    pub inputs: Vec<AudioDeviceInfo>,
    pub outputs: Vec<AudioDeviceInfo>,
}

#[derive(Debug, Clone, Serialize)]
pub struct NodeOnlinePayload {
    pub endpoint_id: String,
    pub relay_url: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SpaceSyncedPayload {
    pub space_id: String,
    pub new_events: usize,
    pub spaces: Vec<Space>,
    pub profiles: BTreeMap<String, UserProfile>,
    pub snapshot: SpaceSnapshot,
    pub custom_emojis: Vec<CustomEmoji>,
    pub custom_stickers: Vec<CustomSticker>,
    pub soundboard_clips: Vec<SoundboardClip>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceParticipantPayload {
    pub space_id: String,
    pub channel_id: Option<String>,
    pub user_id: String,
    pub muted: bool,
    pub deafened: bool,
    pub sharing_screen: bool,
    pub camera_on: bool,
    pub stream_title: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveVoiceSession {
    pub space_id: String,
    pub channel_id: String,
    pub muted: bool,
    pub deafened: bool,
    pub sharing_screen: bool,
    pub camera_on: bool,
    pub stream_title: Option<String>,
    pub watching_broadcaster: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceStatePayload {
    pub session: Option<ActiveVoiceSession>,
    pub participants: Vec<VoiceParticipantPayload>,
    pub speaking_user_ids: Vec<String>,
    pub relay_viewer_count: usize,
    pub is_relay_tree_active: bool,
    pub device_warning: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SpeakingEventPayload {
    pub speaking_user_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AudioLevelEventPayload {
    pub mic_db: f32,
    pub speaking: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct SoundboardPlayedPayload {
    pub space_id: String,
    pub channel_id: String,
    pub user_id: String,
    pub clip_id: String,
    pub clip_name: String,
    pub emoji: String,
    pub is_entrance: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaptureSourcePayload {
    pub id: String,
    pub title: String,
    pub app_name: String,
    pub is_monitor: bool,
    pub width: u32,
    pub height: u32,
    pub thumb_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedClipPayload {
    pub hash: String,
    pub filename: String,
    pub mime: String,
    pub size_bytes: u64,
    pub duration_ms: u64,
    pub width: u16,
    pub height: u16,
    pub frame_count: u32,
    pub has_audio: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StagedAttachment {
    pub hash: String,
    pub filename: String,
    pub mime: String,
    pub size_bytes: u64,
    pub animated: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct BlobFetchedPayload {
    pub hash: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct TypingEventPayload {
    pub space_id: String,
    pub channel_id: String,
    pub user_id: String,
    pub typing_style: Option<String>,
    pub custom_typing_text: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PresenceEventPayload {
    pub user_id: String,
    pub presence: PresenceStatus,
}

#[derive(Debug, Clone, Serialize)]
pub struct PeerErrorPayload {
    pub context: String,
    pub error: String,
}

/// Real local-first + live Iroh P2P Rust backend for the Tauri v2 desktop client.
pub struct AppBackend {
    pub paths: AppPaths,
    pub identity: LocalIdentity,
    pub db: Database,
    pub blobs: BlobStore,
    pub config: Mutex<AppConfig>,
    pub local_profile: Mutex<UserProfile>,
    pub net: RwLock<Option<NetNode>>,
    pub voice: Arc<VoiceEngine>,
    pub screen: Arc<ScreenShareEngine>,
    pub webcam: Arc<WebcamEngine>,
    pub clips: Arc<ClipBuffer>,
    pub sound_player: SoundPlayer,
    pub active_voice: Mutex<Option<ActiveVoiceSession>>,
    pub voice_participants: Mutex<BTreeMap<String, VoiceParticipantPayload>>,
    pub video_channels: Mutex<HashMap<String, Vec<TauriChannel<InvokeResponseBody>>>>,
    pub thumbnail_cache: Mutex<HashMap<String, Vec<u8>>>,
    pub relay_viewer_count: Mutex<(usize, bool)>,
}

impl AppBackend {
    pub fn open(paths: AppPaths) -> Result<Self> {
        let identity = IdentityStore::load_or_create(&paths.identity_path())?;
        let db = Database::open(&paths.db_path())?;
        let blobs = BlobStore::open(paths.blobs_dir())?;
        let config = ConfigStore::load_or_default(&paths.config_path())?;

        let user_id = identity.user_id();
        let existing_profiles = db.list_profiles()?;
        let local_profile = match existing_profiles.get(&user_id).cloned() {
            Some(p) => p,
            None => {
                let mut p = UserProfile::default_for(user_id);
                p.updated_at_ms = Utc::now().timestamp_millis();
                db.upsert_profile_local(&p)?;
                p
            }
        };

        let clips = Arc::new(ClipBuffer::new(
            config.video.clips_enabled,
            config.video.clip_buffer_secs,
        ));
        let voice = Arc::new(VoiceEngine::new());
        voice.update_settings(voice_settings_from_config(&config));
        voice.attach_clip_buffer(Some(Arc::clone(&clips)));

        let screen = Arc::new(ScreenShareEngine::new());
        screen.attach_clip_buffer(Some(Arc::clone(&clips)));

        let backend = Self {
            paths,
            identity,
            db,
            blobs,
            config: Mutex::new(config),
            local_profile: Mutex::new(local_profile),
            net: RwLock::new(None),
            voice,
            screen,
            webcam: Arc::new(WebcamEngine::new()),
            clips,
            sound_player: SoundPlayer::new(),
            active_voice: Mutex::new(None),
            voice_participants: Mutex::new(BTreeMap::new()),
            video_channels: Mutex::new(HashMap::new()),
            thumbnail_cache: Mutex::new(HashMap::new()),
            relay_viewer_count: Mutex::new((0, false)),
        };

        // Seed a real cryptographically signed welcome guild on a brand-new database.
        if backend.db.list_spaces()?.is_empty() {
            backend.seed_welcome_space()?;
        }

        Ok(backend)
    }

    /// Start the live Iroh 1.x QUIC P2P node and attach it to this backend.
    pub async fn start_net(&self, relay_mode: RelayMode) -> Result<NetNode> {
        if let Some(existing) = self.net_node() {
            return Ok(existing);
        }
        let node = NetNode::start_with_relay_mode(
            &self.identity,
            self.db.clone(),
            self.blobs.clone(),
            false,
            relay_mode,
        )
        .await?;
        node.attach_voice_engine(Arc::clone(&self.voice));
        let presence = self.local_profile.lock().unwrap().presence;
        node.set_local_presence(presence);
        *self.net.write().unwrap() = Some(node.clone());
        Ok(node)
    }

    /// Gracefully shut down the attached Iroh node (if running).
    pub async fn shutdown_net(&self) {
        let maybe = self.net.write().unwrap().take();
        if let Some(node) = maybe {
            node.shutdown().await;
        }
    }

    pub fn net_node(&self) -> Option<NetNode> {
        self.net.read().ok().and_then(|g| g.clone())
    }

    fn local_peer_hint_opt(&self) -> Option<PeerHint> {
        self.net_node().map(|n| n.local_peer_hint())
    }

    fn seed_welcome_space(&self) -> Result<()> {
        let space_id = SpaceId::new();
        let general_id = ChannelId::new();
        let voice_id = ChannelId::new();
        let media_id = ChannelId::new();
        let stage_id = ChannelId::new();

        let key = SpaceKey::generate(1);
        self.db.save_space_key(&space_id, &key)?;

        self.apply_signed(
            &space_id,
            EventPayload::SpaceCreated {
                name: "ChudCord HQ".into(),
                description: "Your serverless peer-to-peer Rust guild.".into(),
                is_dm: false,
                dm_peer_id: None,
                default_text_channel_id: general_id.clone(),
                default_voice_channel_id: Some(voice_id.clone()),
            },
        )?;
        self.apply_signed(
            &space_id,
            EventPayload::ChannelHierarchyUpdated {
                channel_id: voice_id,
                category_id: None,
                position: 1,
                bitrate_kbps: 384,
            },
        )?;
        self.apply_signed(
            &space_id,
            EventPayload::ChannelCreated {
                channel_id: media_id,
                name: "media-and-links".into(),
                topic: "1 GB+ resumable BLAKE3 P2P file drops & animated embeds".into(),
                kind: ChannelKind::Text,
                position: 1,
            },
        )?;
        self.apply_signed(
            &space_id,
            EventPayload::ChannelCreated {
                channel_id: stage_id,
                name: "town-hall".into(),
                topic: "Serverless stage & Q&A".into(),
                kind: ChannelKind::Stage,
                position: 2,
            },
        )?;

        let founders_role = GuildRole {
            id: RoleId::new(),
            space_id: space_id.clone(),
            name: "Founders".into(),
            color_rgb: 0x5865F2,
            hoisted: true,
            position: 10,
            permissions: permissions::ADMINISTRATOR,
            mentionable: true,
        };
        let founders_id = founders_role.id.clone();
        self.apply_signed(
            &space_id,
            EventPayload::GuildRoleUpserted {
                role: founders_role,
            },
        )?;
        self.apply_signed(
            &space_id,
            EventPayload::MemberGuildRolesSet {
                target_user_id: self.identity.user_id(),
                role_ids: vec![founders_id],
            },
        )?;

        let profile = self.local_profile.lock().unwrap().clone();
        self.apply_signed(&space_id, EventPayload::ProfileUpdated { profile })?;

        self.apply_signed(
            &space_id,
            EventPayload::MessagePosted {
                message_id: MessageId::new(),
                channel_id: general_id,
                content: "Welcome to **ChudCord** — 100% serverless, local-first, and Ed25519-signed.\n\nCreate or join a guild with a `chudcord://invite/...` ticket, drop 1 GB+ files via chunked BLAKE3 transfers, or hop into **Lounge** for up to **384 kbps Opus** voice."
                    .into(),
                reply_to: None,
                attachments: Vec::new(),
            },
        )?;

        Ok(())
    }

    pub fn apply_signed(&self, space_id: &SpaceId, payload: EventPayload) -> Result<SyncEvent> {
        let last = self.db.last_hlc(space_id)?;
        let hlc = Hlc::tick(last);
        let event = SyncEvent::create_signed(&self.identity, space_id.clone(), hlc, payload)?;
        self.db.apply_event(&event)?;
        Ok(event)
    }

    pub async fn apply_and_broadcast(
        &self,
        space_id: &SpaceId,
        payload: EventPayload,
    ) -> Result<SyncEvent> {
        let event = self.apply_signed(space_id, payload)?;
        if let Some(net) = self.net_node() {
            let _ = net.broadcast_event(space_id, &event).await;
        }
        Ok(event)
    }

    pub fn effective_permissions(&self, space_id: &SpaceId, user_id: UserId) -> Result<u64> {
        let Some(space) = self.db.get_space(space_id)? else {
            return Ok(0);
        };
        if space.owner_id == user_id {
            return Ok(u64::MAX);
        }
        if space.is_dm || space.is_group_dm {
            return Ok(permissions::DEFAULT_MEMBER_PERMISSIONS | permissions::MANAGE_MESSAGES);
        }
        let Some(member) = self.db.get_member(space_id, user_id)? else {
            return Ok(0);
        };
        if matches!(member.role, Role::Owner | Role::Admin) {
            return Ok(u64::MAX);
        }
        let roles = self.db.list_guild_roles(space_id)?;
        let mut mask = permissions::DEFAULT_MEMBER_PERMISSIONS;
        for rid in &member.custom_role_ids {
            if let Some(role) = roles.iter().find(|r| &r.id == rid) {
                mask |= role.permissions;
            }
        }
        Ok(mask)
    }

    pub fn require_permission(&self, space_id: &SpaceId, flag: u64, label: &str) -> Result<()> {
        let mask = self.effective_permissions(space_id, self.identity.user_id())?;
        if !permissions::has_permission(mask, flag) {
            anyhow::bail!("missing permission: {label}");
        }
        Ok(())
    }

    pub fn bootstrap_state(&self) -> Result<BootstrapState> {
        let profiles_map = self.db.list_profiles()?;
        let profiles = profiles_map
            .into_iter()
            .map(|(k, v)| (k.to_hex(), v))
            .collect();
        let (endpoint_id, live_presences) = match self.net_node() {
            Some(net) => (
                net.endpoint_id_string(),
                net.live_peer_presences()
                    .into_iter()
                    .map(|(k, v)| (k.to_hex(), v))
                    .collect(),
            ),
            None => (String::new(), BTreeMap::new()),
        };
        Ok(BootstrapState {
            user_id: self.identity.user_id().to_hex(),
            device_id: self.identity.certificate.device_id.to_hex(),
            endpoint_id,
            profile: self.local_profile.lock().unwrap().clone(),
            config: self.config.lock().unwrap().clone(),
            spaces: self.db.list_spaces()?,
            folders: self.db.list_server_folders()?,
            profiles,
            live_presences,
            known_contacts: self.db.list_known_contacts(self.identity.user_id())?,
            custom_emojis: self.db.list_custom_emojis(None)?,
            custom_stickers: self.db.list_custom_stickers(None)?,
            soundboard_clips: self.db.list_all_soundboard_clips()?,
            active_transfers: self.db.list_active_blob_transfers()?,
        })
    }

    pub fn space_snapshot(&self, space_id: &SpaceId) -> Result<SpaceSnapshot> {
        let channels = self.db.list_channels(space_id)?;
        let members = self.db.list_members(space_id)?;
        let roles = self.db.list_guild_roles(space_id)?;
        let soundboard_clips = self.db.list_soundboard_clips(space_id)?;
        let my_permissions = self.effective_permissions(space_id, self.identity.user_id())?;
        let mut messages = BTreeMap::new();
        let mut pinned_messages = BTreeMap::new();
        let mut polls = BTreeMap::new();
        for ch in &channels {
            if matches!(
                ch.kind,
                ChannelKind::Text | ChannelKind::Thread | ChannelKind::Forum
            ) {
                messages.insert(ch.id.0.clone(), self.db.list_messages(&ch.id, 200)?);
                pinned_messages.insert(ch.id.0.clone(), self.db.list_pinned_messages(&ch.id)?);
                polls.insert(ch.id.0.clone(), self.db.list_polls(&ch.id)?);
            }
        }
        Ok(SpaceSnapshot {
            channels,
            members,
            roles,
            soundboard_clips,
            messages,
            pinned_messages,
            polls,
            my_permissions,
        })
    }

    fn profiles_hex_map(&self) -> Result<BTreeMap<String, UserProfile>> {
        Ok(self
            .db
            .list_profiles()?
            .into_iter()
            .map(|(k, v)| (k.to_hex(), v))
            .collect())
    }

    // -------------------------------------------------------------------------
    // Guilds & Invites
    // -------------------------------------------------------------------------

    pub async fn create_space(
        &self,
        name: &str,
        description: &str,
        vanity_slug: Option<String>,
    ) -> Result<Space> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            anyhow::bail!("guild name cannot be empty");
        }
        let space_id = SpaceId::new();
        let general_id = ChannelId::new();
        let voice_id = ChannelId::new();
        let key = SpaceKey::generate(1);
        self.db.save_space_key(&space_id, &key)?;

        self.apply_signed(
            &space_id,
            EventPayload::SpaceCreated {
                name: trimmed.to_string(),
                description: description.trim().to_string(),
                is_dm: false,
                dm_peer_id: None,
                default_text_channel_id: general_id,
                default_voice_channel_id: Some(voice_id.clone()),
            },
        )?;
        self.apply_signed(
            &space_id,
            EventPayload::ChannelHierarchyUpdated {
                channel_id: voice_id,
                category_id: None,
                position: 1,
                bitrate_kbps: 384,
            },
        )?;
        let slug = vanity_slug
            .map(|s| s.trim().to_lowercase().replace(' ', "-"))
            .filter(|s| !s.is_empty());
        if slug.is_some() {
            self.apply_signed(
                &space_id,
                EventPayload::SpaceBrandingUpdated {
                    banner_blob: None,
                    splash_blob: None,
                    vanity_slug: slug,
                },
            )?;
        }
        let founders = GuildRole {
            id: RoleId::new(),
            space_id: space_id.clone(),
            name: "Founders".into(),
            color_rgb: 0x5865F2,
            hoisted: true,
            position: 100,
            permissions: permissions::ADMINISTRATOR,
            mentionable: true,
        };
        let fid = founders.id.clone();
        self.apply_signed(&space_id, EventPayload::GuildRoleUpserted { role: founders })?;
        self.apply_signed(
            &space_id,
            EventPayload::MemberGuildRolesSet {
                target_user_id: self.identity.user_id(),
                role_ids: vec![fid],
            },
        )?;
        let hint_json = self
            .local_peer_hint_opt()
            .and_then(|h| serde_json::to_string(&h).ok());
        self.apply_signed(
            &space_id,
            EventPayload::MemberJoined {
                user_id: self.identity.user_id(),
                role: Role::Owner,
                x25519_public: self.identity.x25519_public(),
                endpoint_hint: hint_json,
            },
        )?;
        let profile = self.local_profile.lock().unwrap().clone();
        self.apply_signed(&space_id, EventPayload::ProfileUpdated { profile })?;

        self.db
            .get_space(&space_id)?
            .ok_or_else(|| anyhow::anyhow!("created space missing from sqlite"))
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn update_space(
        &self,
        space_id: &str,
        name: String,
        description: String,
        vanity_slug: Option<String>,
        icon_blob: Option<String>,
        banner_blob: Option<String>,
        splash_blob: Option<String>,
    ) -> Result<Space> {
        let sp = SpaceId(space_id.to_string());
        self.require_permission(&sp, permissions::MANAGE_GUILD, "Manage Server")?;
        let current = self
            .db
            .get_space(&sp)?
            .ok_or_else(|| anyhow::anyhow!("space not found"))?;
        let next_icon = match icon_blob {
            Some(s) if s.is_empty() => None,
            Some(s) => Some(BlobHash(s)),
            None => current.icon_blob,
        };
        let next_banner = match banner_blob {
            Some(s) if s.is_empty() => None,
            Some(s) => Some(BlobHash(s)),
            None => current.banner_blob,
        };
        let next_splash = match splash_blob {
            Some(s) if s.is_empty() => None,
            Some(s) => Some(BlobHash(s)),
            None => current.splash_blob,
        };
        self.apply_and_broadcast(
            &sp,
            EventPayload::SpaceUpdated {
                name: name.trim().to_string(),
                description: description.trim().to_string(),
                icon_blob: next_icon,
            },
        )
        .await?;
        let clean_slug = vanity_slug
            .map(|s| s.trim().to_lowercase().replace(' ', "-"))
            .filter(|s| !s.is_empty());
        self.apply_and_broadcast(
            &sp,
            EventPayload::SpaceBrandingUpdated {
                banner_blob: next_banner,
                splash_blob: next_splash,
                vanity_slug: clean_slug,
            },
        )
        .await?;
        self.db
            .get_space(&sp)?
            .ok_or_else(|| anyhow::anyhow!("space missing after update"))
    }

    pub fn leave_space(&self, space_id: &str) -> Result<()> {
        self.db.delete_space_local(&SpaceId(space_id.to_string()))?;
        Ok(())
    }

    pub async fn generate_invite_ticket(
        &self,
        space_id: &str,
        vanity_slug: Option<String>,
    ) -> Result<String> {
        let sp = SpaceId(space_id.to_string());
        let space = self
            .db
            .get_space(&sp)?
            .ok_or_else(|| anyhow::anyhow!("space not found"))?;
        let key = self
            .db
            .get_latest_space_key(&sp)?
            .ok_or_else(|| anyhow::anyhow!("space key missing"))?;

        let mut slug = space.vanity_slug.clone();
        if let Some(raw_slug) = vanity_slug {
            let cleaned = raw_slug.trim().to_lowercase().replace(' ', "-");
            let next_slug = if cleaned.is_empty() {
                None
            } else {
                Some(cleaned)
            };
            if next_slug != space.vanity_slug
                && permissions::has_permission(
                    self.effective_permissions(&sp, self.identity.user_id())?,
                    permissions::MANAGE_GUILD,
                )
            {
                self.apply_and_broadcast(
                    &sp,
                    EventPayload::SpaceBrandingUpdated {
                        banner_blob: space.banner_blob.clone(),
                        splash_blob: space.splash_blob.clone(),
                        vanity_slug: next_slug.clone(),
                    },
                )
                .await?;
                slug = next_slug;
            }
        }

        let mut peers = self.db.list_peer_hints(&sp)?;
        if let Some(my_hint) = self.local_peer_hint_opt() {
            if !peers.iter().any(|p| p.endpoint_id == my_hint.endpoint_id) {
                peers.insert(0, my_hint);
            }
        }

        let ticket = InviteTicket {
            version: 1,
            space_id: sp,
            space_name: space.name,
            space_key: key,
            inviter_user_id: self.identity.user_id(),
            vanity_slug: slug,
            bootstrap_peers: peers,
        };
        Ok(ticket.encode()?)
    }

    pub async fn join_space_by_ticket(&self, raw_ticket: &str) -> Result<Space> {
        let ticket = InviteTicket::decode(raw_ticket)?;
        self.db.save_space_key(&ticket.space_id, &ticket.space_key)?;
        for hint in &ticket.bootstrap_peers {
            let _ = self.db.upsert_peer_hint(&ticket.space_id, hint);
        }
        self.db.ensure_placeholder_space(
            &ticket.space_id,
            &ticket.space_name,
            ticket.inviter_user_id,
            false,
            None,
            ticket.space_key.epoch,
        )?;

        if let Some(net) = self.net_node() {
            let my_ep = net.endpoint_id_string();
            for hint in &ticket.bootstrap_peers {
                if hint.endpoint_id != my_ep {
                    let _ = net.sync_space_with_peer(&ticket.space_id, hint).await;
                }
            }
        }

        let hint_json = self
            .local_peer_hint_opt()
            .and_then(|h| serde_json::to_string(&h).ok());
        self.apply_and_broadcast(
            &ticket.space_id,
            EventPayload::MemberJoined {
                user_id: self.identity.user_id(),
                role: Role::Member,
                x25519_public: self.identity.x25519_public(),
                endpoint_hint: hint_json,
            },
        )
        .await?;
        let profile = self.local_profile.lock().unwrap().clone();
        self.apply_and_broadcast(&ticket.space_id, EventPayload::ProfileUpdated { profile })
            .await?;

        self.auto_fetch_space_media(&ticket.space_id).await;

        self.db
            .get_space(&ticket.space_id)?
            .ok_or_else(|| anyhow::anyhow!("joined space missing from sqlite"))
    }

    // -------------------------------------------------------------------------
    // Channels & Threads
    // -------------------------------------------------------------------------

    pub async fn create_channel(
        &self,
        space_id: &str,
        name: &str,
        kind: &str,
        topic: Option<String>,
        category_id: Option<String>,
        bitrate_kbps: Option<u32>,
    ) -> Result<Channel> {
        let sp = SpaceId(space_id.to_string());
        self.require_permission(&sp, permissions::MANAGE_CHANNELS, "Manage Channels")?;
        let ch_id = ChannelId::new();
        let existing = self.db.list_channels(&sp)?;
        let position = existing.len() as i32;
        let ch_kind = ChannelKind::from_str_lossy(&kind.to_lowercase());
        self.apply_and_broadcast(
            &sp,
            EventPayload::ChannelCreated {
                channel_id: ch_id.clone(),
                name: name.trim().to_string(),
                topic: topic.unwrap_or_default().trim().to_string(),
                kind: ch_kind,
                position,
            },
        )
        .await?;
        let br = bitrate_kbps
            .unwrap_or(if ch_kind == ChannelKind::Voice { 384 } else { 96 })
            .clamp(32, 384);
        if category_id.is_some() || ch_kind == ChannelKind::Voice || bitrate_kbps.is_some() {
            self.apply_and_broadcast(
                &sp,
                EventPayload::ChannelHierarchyUpdated {
                    channel_id: ch_id.clone(),
                    category_id: category_id.map(ChannelId),
                    position,
                    bitrate_kbps: br,
                },
            )
            .await?;
        }
        self.db
            .list_channels(&sp)?
            .into_iter()
            .find(|c| c.id == ch_id)
            .ok_or_else(|| anyhow::anyhow!("created channel missing from sqlite"))
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn update_channel(
        &self,
        space_id: &str,
        channel_id: &str,
        name: String,
        topic: String,
        category_id: Option<String>,
        position: i32,
        bitrate_kbps: u32,
    ) -> Result<Channel> {
        let sp = SpaceId(space_id.to_string());
        self.require_permission(&sp, permissions::MANAGE_CHANNELS, "Manage Channels")?;
        let ch_id = ChannelId(channel_id.to_string());
        self.apply_and_broadcast(
            &sp,
            EventPayload::ChannelUpdated {
                channel_id: ch_id.clone(),
                name: name.trim().to_string(),
                topic: topic.trim().to_string(),
            },
        )
        .await?;
        self.apply_and_broadcast(
            &sp,
            EventPayload::ChannelHierarchyUpdated {
                channel_id: ch_id.clone(),
                category_id: category_id.filter(|s| !s.is_empty()).map(ChannelId),
                position,
                bitrate_kbps: bitrate_kbps.clamp(32, 384),
            },
        )
        .await?;
        self.db
            .list_channels(&sp)?
            .into_iter()
            .find(|c| c.id == ch_id)
            .ok_or_else(|| anyhow::anyhow!("updated channel missing from sqlite"))
    }

    pub async fn delete_channel(&self, space_id: &str, channel_id: &str) -> Result<()> {
        let sp = SpaceId(space_id.to_string());
        self.require_permission(&sp, permissions::MANAGE_CHANNELS, "Manage Channels")?;
        self.apply_and_broadcast(
            &sp,
            EventPayload::ChannelDeleted {
                channel_id: ChannelId(channel_id.to_string()),
            },
        )
        .await?;
        Ok(())
    }

    pub async fn create_thread(
        &self,
        space_id: &str,
        parent_channel_id: &str,
        starter_message_id: Option<String>,
        name: &str,
    ) -> Result<Channel> {
        let sp = SpaceId(space_id.to_string());
        self.require_permission(&sp, permissions::CREATE_THREADS, "Create Threads")?;
        let thread_id = ChannelId::new();
        self.apply_and_broadcast(
            &sp,
            EventPayload::ThreadCreated {
                thread_id: thread_id.clone(),
                parent_channel_id: ChannelId(parent_channel_id.to_string()),
                starter_message_id: starter_message_id.map(MessageId),
                name: name.trim().to_string(),
            },
        )
        .await?;
        self.db
            .list_channels(&sp)?
            .into_iter()
            .find(|c| c.id == thread_id)
            .ok_or_else(|| anyhow::anyhow!("created thread missing from sqlite"))
    }

    // -------------------------------------------------------------------------
    // Roles & Member Management
    // -------------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    pub async fn upsert_guild_role(
        &self,
        space_id: &str,
        role_id: Option<String>,
        name: String,
        color_rgb: u32,
        hoisted: bool,
        position: i32,
        permissions_mask: u64,
        mentionable: bool,
    ) -> Result<GuildRole> {
        let sp = SpaceId(space_id.to_string());
        self.require_permission(&sp, permissions::MANAGE_ROLES, "Manage Roles")?;
        let role = GuildRole {
            id: role_id
                .filter(|s| !s.is_empty())
                .map(RoleId)
                .unwrap_or_else(RoleId::new),
            space_id: sp.clone(),
            name: name.trim().to_string(),
            color_rgb: color_rgb & 0xFFFFFF,
            hoisted,
            position,
            permissions: permissions_mask,
            mentionable,
        };
        self.apply_and_broadcast(&sp, EventPayload::GuildRoleUpserted { role: role.clone() })
            .await?;
        Ok(role)
    }

    pub async fn delete_guild_role(&self, space_id: &str, role_id: &str) -> Result<()> {
        let sp = SpaceId(space_id.to_string());
        self.require_permission(&sp, permissions::MANAGE_ROLES, "Manage Roles")?;
        self.apply_and_broadcast(
            &sp,
            EventPayload::GuildRoleDeleted {
                role_id: RoleId(role_id.to_string()),
            },
        )
        .await?;
        Ok(())
    }

    pub async fn set_member_guild_roles(
        &self,
        space_id: &str,
        target_user_id: &str,
        role_ids: Vec<String>,
    ) -> Result<()> {
        let sp = SpaceId(space_id.to_string());
        self.require_permission(&sp, permissions::MANAGE_ROLES, "Manage Roles")?;
        let target = UserId::from_hex(target_user_id)?;
        self.apply_and_broadcast(
            &sp,
            EventPayload::MemberGuildRolesSet {
                target_user_id: target,
                role_ids: role_ids.into_iter().map(RoleId).collect(),
            },
        )
        .await?;
        Ok(())
    }

    pub async fn kick_member(&self, space_id: &str, target_user_id: &str) -> Result<()> {
        let sp = SpaceId(space_id.to_string());
        self.require_permission(&sp, permissions::KICK_MEMBERS, "Kick Members")?;
        let target = UserId::from_hex(target_user_id)?;
        if target == self.identity.user_id() {
            anyhow::bail!("cannot kick yourself");
        }
        let space = self
            .db
            .get_space(&sp)?
            .ok_or_else(|| anyhow::anyhow!("space not found"))?;
        if target == space.owner_id {
            anyhow::bail!("cannot kick the server owner");
        }

        // 1. Mark kicked and broadcast under the current key.
        self.apply_and_broadcast(
            &sp,
            EventPayload::MemberKicked {
                target_user_id: target,
            },
        )
        .await?;

        // 2. Rotate SpaceKey epoch so kicked peer cannot decrypt future messages.
        if let Some(prev_key) = self.db.get_latest_space_key(&sp)? {
            let next_key = SpaceKey::generate(prev_key.epoch.saturating_add(1));
            let mut sealed_keys = BTreeMap::new();
            for m in self.db.list_members(&sp)? {
                if m.user_id == target {
                    continue;
                }
                if let Some(pk) = m.x25519_public {
                    if let Ok(sealed) =
                        seal_space_key_for_member(&self.identity.x25519_secret, &pk, &next_key)
                    {
                        sealed_keys.insert(m.user_id.to_hex(), sealed);
                    }
                }
            }
            // Broadcast KeyEpochRotated encrypted with `prev_key` (because `next_key` isn't saved yet).
            let rotate_ev = self.apply_signed(
                &sp,
                EventPayload::KeyEpochRotated {
                    new_epoch: next_key.epoch,
                    sealed_keys,
                },
            )?;
            if let Some(net) = self.net_node() {
                let _ = net.broadcast_event(&sp, &rotate_ev).await;
            }
            // Now persist `next_key` as the new latest key!
            self.db.save_space_key(&sp, &next_key)?;
        }
        Ok(())
    }

    // -------------------------------------------------------------------------
    // Messaging, Pins, Polls, Reactions & Custom Typing
    // -------------------------------------------------------------------------

    pub async fn send_message(
        &self,
        space_id: &str,
        channel_id: &str,
        content: String,
        reply_to: Option<String>,
        attachments: Option<Vec<AttachmentRef>>,
    ) -> Result<ChatMessage> {
        let trimmed = content.trim();
        let atts = attachments.unwrap_or_default();
        if trimmed.is_empty() && atts.is_empty() {
            anyhow::bail!("message cannot be empty");
        }
        if trimmed.chars().count() > MAX_MESSAGE_CHARS {
            anyhow::bail!("message exceeds {MAX_MESSAGE_CHARS} character limit");
        }
        let sp = SpaceId(space_id.to_string());
        self.require_permission(&sp, permissions::SEND_MESSAGES, "Send Messages")?;
        let ch = ChannelId(channel_id.to_string());
        let msg_id = MessageId::new();
        let reply = reply_to.map(MessageId);
        let ev = self
            .apply_and_broadcast(
                &sp,
                EventPayload::MessagePosted {
                    message_id: msg_id.clone(),
                    channel_id: ch.clone(),
                    content: trimmed.to_string(),
                    reply_to: reply.clone(),
                    attachments: atts.clone(),
                },
            )
            .await?;
        Ok(ChatMessage {
            id: msg_id,
            space_id: sp,
            channel_id: ch,
            author_id: self.identity.user_id(),
            content: trimmed.to_string(),
            reply_to: reply,
            attachments: atts,
            reactions: BTreeMap::new(),
            super_reactions: BTreeMap::new(),
            pinned: false,
            thread_id: None,
            poll_id: None,
            created_at_ms: ev.hlc.physical_ms,
            edited_at_ms: None,
            deleted: false,
        })
    }

    pub async fn edit_message(
        &self,
        space_id: &str,
        message_id: &str,
        new_content: String,
    ) -> Result<()> {
        let trimmed = new_content.trim();
        if trimmed.is_empty() {
            anyhow::bail!("message cannot be empty");
        }
        if trimmed.chars().count() > MAX_MESSAGE_CHARS {
            anyhow::bail!("message exceeds {MAX_MESSAGE_CHARS} character limit");
        }
        let sp = SpaceId(space_id.to_string());
        let mid = MessageId(message_id.to_string());
        let existing = self
            .db
            .get_message(&mid)?
            .ok_or_else(|| anyhow::anyhow!("message not found"))?;
        if existing.author_id != self.identity.user_id() {
            anyhow::bail!("you can only edit your own messages");
        }
        self.apply_and_broadcast(
            &sp,
            EventPayload::MessageEdited {
                message_id: mid,
                new_content: trimmed.to_string(),
            },
        )
        .await?;
        Ok(())
    }

    pub async fn delete_message(&self, space_id: &str, message_id: &str) -> Result<()> {
        let sp = SpaceId(space_id.to_string());
        let mid = MessageId(message_id.to_string());
        let existing = self
            .db
            .get_message(&mid)?
            .ok_or_else(|| anyhow::anyhow!("message not found"))?;
        if existing.author_id != self.identity.user_id() {
            self.require_permission(&sp, permissions::MANAGE_MESSAGES, "Manage Messages")?;
        }
        self.apply_and_broadcast(&sp, EventPayload::MessageDeleted { message_id: mid })
            .await?;
        Ok(())
    }

    pub async fn toggle_pin_message(
        &self,
        space_id: &str,
        message_id: &str,
        pinned: bool,
    ) -> Result<()> {
        let sp = SpaceId(space_id.to_string());
        self.require_permission(&sp, permissions::MANAGE_MESSAGES, "Manage Messages")?;
        self.apply_and_broadcast(
            &sp,
            EventPayload::MessagePinToggled {
                message_id: MessageId(message_id.to_string()),
                pinned,
            },
        )
        .await?;
        Ok(())
    }

    pub async fn create_poll(
        &self,
        space_id: &str,
        channel_id: &str,
        question: String,
        options: Vec<PollOption>,
        allow_multiselect: bool,
        duration_hours: Option<u32>,
    ) -> Result<Poll> {
        let q = question.trim();
        if q.is_empty() {
            anyhow::bail!("poll question cannot be empty");
        }
        let clean_opts: Vec<PollOption> = options
            .into_iter()
            .filter(|o| !o.text.trim().is_empty())
            .collect();
        if clean_opts.len() < 2 {
            anyhow::bail!("poll requires at least 2 options");
        }
        let sp = SpaceId(space_id.to_string());
        self.require_permission(&sp, permissions::SEND_MESSAGES, "Send Messages")?;
        let ch = ChannelId(channel_id.to_string());
        let msg_id = MessageId::new();
        let poll_id = PollId::new();
        let now_ms = Utc::now().timestamp_millis();
        let expires_at_ms = duration_hours.map(|h| now_ms + (h as i64) * 3_600_000);

        self.apply_and_broadcast(
            &sp,
            EventPayload::MessagePosted {
                message_id: msg_id.clone(),
                channel_id: ch.clone(),
                content: format!("**Poll:** {q}"),
                reply_to: None,
                attachments: Vec::new(),
            },
        )
        .await?;

        let poll = Poll {
            id: poll_id,
            space_id: sp.clone(),
            channel_id: ch,
            message_id: msg_id,
            question: q.to_string(),
            options: clean_opts,
            allow_multiselect,
            expires_at_ms,
            closed: false,
            created_at_ms: now_ms,
            votes: BTreeMap::new(),
        };
        self.apply_and_broadcast(&sp, EventPayload::PollCreated { poll: poll.clone() })
            .await?;
        Ok(poll)
    }

    pub async fn vote_poll(
        &self,
        space_id: &str,
        poll_id: &str,
        option_indices: Vec<usize>,
    ) -> Result<()> {
        let sp = SpaceId(space_id.to_string());
        self.apply_and_broadcast(
            &sp,
            EventPayload::PollVoteSet {
                poll_id: PollId(poll_id.to_string()),
                option_indices,
            },
        )
        .await?;
        Ok(())
    }

    pub async fn toggle_reaction(
        &self,
        space_id: &str,
        message_id: &str,
        emoji: &str,
        is_super: bool,
    ) -> Result<()> {
        let sp = SpaceId(space_id.to_string());
        let mid = MessageId(message_id.to_string());
        let me = self.identity.user_id();
        let msg = self.db.get_message(&mid)?;
        let already = msg.as_ref().is_some_and(|m| {
            if is_super {
                m.super_reactions
                    .get(emoji)
                    .is_some_and(|users| users.contains(&me))
            } else {
                m.reactions
                    .get(emoji)
                    .is_some_and(|users| users.contains(&me))
            }
        });
        let payload = if already {
            EventPayload::ReactionRemoved {
                message_id: mid,
                emoji: emoji.to_string(),
            }
        } else if is_super {
            EventPayload::SuperReactionAdded {
                message_id: mid,
                emoji: emoji.to_string(),
            }
        } else {
            EventPayload::ReactionAdded {
                message_id: mid,
                emoji: emoji.to_string(),
            }
        };
        self.apply_and_broadcast(&sp, payload).await?;
        Ok(())
    }

    pub async fn send_typing(&self, space_id: &str, channel_id: &str) -> Result<()> {
        if let Some(net) = self.net_node() {
            let prof = self.local_profile.lock().unwrap().clone();
            net.broadcast_typing_custom(
                SpaceId(space_id.to_string()),
                ChannelId(channel_id.to_string()),
                prof.typing_style,
                prof.custom_typing_text,
            )
            .await;
        }
        Ok(())
    }

    // -------------------------------------------------------------------------
    // Friends, 1:1 DMs & Encrypted Group DMs
    // -------------------------------------------------------------------------

    pub fn generate_friend_ticket(&self) -> Result<String> {
        let prof = self.local_profile.lock().unwrap().clone();
        let hint = self.local_peer_hint_opt().unwrap_or(PeerHint {
            endpoint_id: self.identity.certificate.device_id.to_hex(),
            relay_url: None,
            direct_addrs: Vec::new(),
        });
        let ticket = FriendTicket {
            version: 1,
            user_id: self.identity.user_id(),
            display_name: prof.display_name,
            x25519_public: self.identity.x25519_public(),
            peer_hint: hint,
        };
        Ok(ticket.encode()?)
    }

    pub async fn add_friend_by_ticket(&self, raw_ticket: &str) -> Result<Space> {
        let ticket = FriendTicket::decode(raw_ticket)?;
        if ticket.user_id == self.identity.user_id() {
            anyhow::bail!("cannot add yourself as a friend");
        }
        let dm_space_id = SpaceId::for_dm(self.identity.user_id(), ticket.user_id);
        let dm_key = derive_dm_key(&self.identity.x25519_secret, &ticket.x25519_public);
        self.db.save_space_key(&dm_space_id, &dm_key)?;
        self.db.upsert_peer_hint(&dm_space_id, &ticket.peer_hint)?;

        let profiles = self.db.list_profiles()?;
        if !profiles.contains_key(&ticket.user_id) {
            let mut p = UserProfile::default_for(ticket.user_id);
            p.display_name = ticket.display_name.clone();
            p.updated_at_ms = 0;
            self.db.upsert_profile_local(&p)?;
        }

        if self.db.get_space(&dm_space_id)?.is_none() {
            let ch_id = ChannelId::new();
            self.apply_signed(
                &dm_space_id,
                EventPayload::SpaceCreated {
                    name: ticket.display_name.clone(),
                    description: "End-to-end encrypted direct message".into(),
                    is_dm: true,
                    dm_peer_id: Some(ticket.user_id),
                    default_text_channel_id: ch_id,
                    default_voice_channel_id: None,
                },
            )?;
        }

        let peer_hint_json = serde_json::to_string(&ticket.peer_hint).ok();
        self.apply_signed(
            &dm_space_id,
            EventPayload::MemberJoined {
                user_id: ticket.user_id,
                role: Role::Member,
                x25519_public: ticket.x25519_public,
                endpoint_hint: peer_hint_json,
            },
        )?;
        let my_profile = self.local_profile.lock().unwrap().clone();
        self.apply_and_broadcast(
            &dm_space_id,
            EventPayload::ProfileUpdated {
                profile: my_profile.clone(),
            },
        )
        .await?;

        if let Some(net) = self.net_node() {
            net.send_dm_handshake(dm_space_id.clone(), my_profile, ticket.peer_hint.clone())
                .await;
            let _ = net
                .sync_space_with_peer(&dm_space_id, &ticket.peer_hint)
                .await;
        }

        self.db
            .get_space(&dm_space_id)?
            .ok_or_else(|| anyhow::anyhow!("DM space missing from sqlite"))
    }

    pub async fn start_dm_with_user(&self, target_user_id: &str) -> Result<Space> {
        let target = UserId::from_hex(target_user_id)?;
        if target == self.identity.user_id() {
            anyhow::bail!("cannot open a DM with yourself");
        }
        let dm_space_id = SpaceId::for_dm(self.identity.user_id(), target);
        if let Some(existing) = self.db.get_space(&dm_space_id)? {
            return Ok(existing);
        }
        let contacts = self.db.list_known_contacts(self.identity.user_id())?;
        let contact = contacts
            .into_iter()
            .find(|m| m.user_id == target)
            .ok_or_else(|| anyhow::anyhow!("peer contact not found — add via friend ticket"))?;
        let pk = contact
            .x25519_public
            .ok_or_else(|| anyhow::anyhow!("peer missing X25519 key"))?;
        let dm_key = derive_dm_key(&self.identity.x25519_secret, &pk);
        self.db.save_space_key(&dm_space_id, &dm_key)?;

        let peer_name = self
            .db
            .list_profiles()?
            .get(&target)
            .map(|p| p.display_name.clone())
            .unwrap_or_else(|| target.short_id());

        let parsed_hint = contact.endpoint_hint.as_deref().and_then(|raw| {
            serde_json::from_str::<PeerHint>(raw).ok().or_else(|| {
                if raw.trim().is_empty() {
                    None
                } else {
                    Some(PeerHint {
                        endpoint_id: raw.to_string(),
                        relay_url: None,
                        direct_addrs: Vec::new(),
                    })
                }
            })
        });
        if let Some(ref hint) = parsed_hint {
            let _ = self.db.upsert_peer_hint(&dm_space_id, hint);
        }

        let ch_id = ChannelId::new();
        self.apply_signed(
            &dm_space_id,
            EventPayload::SpaceCreated {
                name: peer_name,
                description: "End-to-end encrypted direct message".into(),
                is_dm: true,
                dm_peer_id: Some(target),
                default_text_channel_id: ch_id,
                default_voice_channel_id: None,
            },
        )?;
        self.apply_signed(
            &dm_space_id,
            EventPayload::MemberJoined {
                user_id: target,
                role: Role::Member,
                x25519_public: pk,
                endpoint_hint: contact.endpoint_hint,
            },
        )?;
        let my_profile = self.local_profile.lock().unwrap().clone();
        self.apply_signed(
            &dm_space_id,
            EventPayload::ProfileUpdated {
                profile: my_profile.clone(),
            },
        )?;

        if let (Some(net), Some(hint)) = (self.net_node(), parsed_hint) {
            net.send_dm_handshake(dm_space_id.clone(), my_profile, hint.clone())
                .await;
            let _ = net.sync_space_with_peer(&dm_space_id, &hint).await;
        }

        self.db
            .get_space(&dm_space_id)?
            .ok_or_else(|| anyhow::anyhow!("DM space missing"))
    }

    pub async fn create_group_dm(
        &self,
        name: &str,
        member_user_ids: Vec<String>,
    ) -> Result<Space> {
        let trimmed = name.trim();
        let group_name = if trimmed.is_empty() {
            "Group DM".to_string()
        } else {
            trimmed.to_string()
        };
        let space_id = SpaceId::for_group_dm();
        let key = SpaceKey::generate(1);
        self.db.save_space_key(&space_id, &key)?;

        let mut parsed_members = Vec::new();
        for raw in member_user_ids {
            if let Ok(uid) = UserId::from_hex(&raw) {
                if uid != self.identity.user_id() && !parsed_members.contains(&uid) {
                    parsed_members.push(uid);
                }
            }
        }

        // Snapshot known contacts BEFORE GroupDmCreated inserts stub member rows (with NULL keys/hints).
        let contacts = self.db.list_known_contacts(self.identity.user_id())?;

        let text_id = ChannelId::new();
        let voice_id = ChannelId::new();
        self.apply_signed(
            &space_id,
            EventPayload::GroupDmCreated {
                name: group_name.clone(),
                member_ids: parsed_members.clone(),
                default_text_channel_id: text_id,
                default_voice_channel_id: Some(voice_id),
            },
        )?;
        let my_hint = self.local_peer_hint_opt();
        self.apply_signed(
            &space_id,
            EventPayload::MemberJoined {
                user_id: self.identity.user_id(),
                role: Role::Owner,
                x25519_public: self.identity.x25519_public(),
                endpoint_hint: my_hint.as_ref().and_then(|h| serde_json::to_string(h).ok()),
            },
        )?;
        let my_profile = self.local_profile.lock().unwrap().clone();
        self.apply_signed(
            &space_id,
            EventPayload::ProfileUpdated {
                profile: my_profile.clone(),
            },
        )?;

        let mut peer_hints = Vec::new();
        if let Some(ref mh) = my_hint {
            peer_hints.push(mh.clone());
        }
        let mut invite_targets: Vec<(UserId, [u8; 32], PeerHint)> = Vec::new();

        for uid in &parsed_members {
            if let Some(c) = contacts.iter().find(|m| &m.user_id == uid) {
                let parsed_hint = c.endpoint_hint.as_deref().and_then(|raw| {
                    serde_json::from_str::<PeerHint>(raw).ok().or_else(|| {
                        if raw.trim().is_empty() {
                            None
                        } else {
                            Some(PeerHint {
                                endpoint_id: raw.to_string(),
                                relay_url: None,
                                direct_addrs: Vec::new(),
                            })
                        }
                    })
                });
                if let Some(ref h) = parsed_hint {
                    let _ = self.db.upsert_peer_hint(&space_id, h);
                    peer_hints.push(h.clone());
                }
                if let (Some(pk), Some(h)) = (c.x25519_public, parsed_hint) {
                    let _ = self.apply_signed(
                        &space_id,
                        EventPayload::MemberJoined {
                            user_id: *uid,
                            role: Role::Member,
                            x25519_public: pk,
                            endpoint_hint: c.endpoint_hint.clone(),
                        },
                    );
                    invite_targets.push((*uid, pk, h));
                }
            }
        }

        if let Some(net) = self.net_node() {
            for (_uid, pk, target_hint) in invite_targets {
                if let Ok(sealed) =
                    seal_space_key_for_member(&self.identity.x25519_secret, &pk, &key)
                {
                    net.send_group_dm_invite(
                        space_id.clone(),
                        group_name.clone(),
                        sealed,
                        my_profile.clone(),
                        peer_hints.clone(),
                        target_hint,
                    )
                    .await;
                }
            }
        }

        self.db
            .get_space(&space_id)?
            .ok_or_else(|| anyhow::anyhow!("group DM missing from sqlite"))
    }

    // -------------------------------------------------------------------------
    // Profiles, Config & Assets
    // -------------------------------------------------------------------------

    pub async fn update_profile(&self, mut profile: UserProfile) -> Result<UserProfile> {
        profile.user_id = self.identity.user_id();
        profile.updated_at_ms = Utc::now().timestamp_millis();
        self.db.upsert_profile_local(&profile)?;
        *self.local_profile.lock().unwrap() = profile.clone();
        if let Some(net) = self.net_node() {
            net.set_local_presence(profile.presence);
            let net_hb = net.clone();
            tokio::spawn(async move {
                net_hb.broadcast_heartbeat().await;
            });
        }
        for sp in self.db.list_spaces()? {
            let _ = self
                .apply_and_broadcast(
                    &sp.id,
                    EventPayload::ProfileUpdated {
                        profile: profile.clone(),
                    },
                )
                .await;
        }
        Ok(profile)
    }

    pub async fn update_space_member_profile(
        &self,
        space_id: &str,
        mut member_profile: SpaceMemberProfile,
    ) -> Result<()> {
        member_profile.updated_at_ms = Utc::now().timestamp_millis();
        let sp = SpaceId(space_id.to_string());
        self.apply_and_broadcast(
            &sp,
            EventPayload::SpaceMemberProfileUpdated { member_profile },
        )
        .await?;
        Ok(())
    }

    pub fn update_config(&self, config: AppConfig) -> Result<AppConfig> {
        ConfigStore::save(&self.paths.config_path(), &config)?;
        self.voice.update_settings(voice_settings_from_config(&config));
        self.clips
            .set_config(config.video.clips_enabled, config.video.clip_buffer_secs);
        *self.config.lock().unwrap() = config.clone();
        Ok(config)
    }

    // -------------------------------------------------------------------------
    // Phase 5: Voice (384 kbps Opus), Screen Share (4K60), Webcam, Clips & Soundboard
    // -------------------------------------------------------------------------

    pub fn push_binary_video_frame(
        &self,
        stream_key: &str,
        packet: &VideoPacket,
        fps_x10: u16,
        bitrate_kbps: u32,
        hop_count: u8,
    ) {
        let mut map = match self.video_channels.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        let Some(subs) = map.get_mut(stream_key) else {
            return;
        };
        if subs.is_empty() {
            return;
        }
        let bytes = pack_video_packet_binary(packet, fps_x10, bitrate_kbps, hop_count);
        subs.retain(|ch| ch.send(InvokeResponseBody::Raw(bytes.clone())).is_ok());
        if subs.is_empty() {
            map.remove(stream_key);
        }
    }

    pub fn voice_state_payload(&self) -> VoiceStatePayload {
        let session = self.active_voice.lock().ok().and_then(|g| g.clone());
        let participants: Vec<VoiceParticipantPayload> = self
            .voice_participants
            .lock()
            .map(|m| m.values().filter(|p| p.channel_id.is_some()).cloned().collect())
            .unwrap_or_default();
        let mut speaking_user_ids: Vec<String> = self
            .voice
            .speaking_peers()
            .into_iter()
            .map(|u| u.to_hex())
            .collect();
        if self.voice.is_self_speaking() {
            speaking_user_ids.push(self.identity.user_id().to_hex());
        }
        let (relay_viewer_count, is_relay_tree_active) =
            self.relay_viewer_count.lock().map(|g| *g).unwrap_or((0, false));
        VoiceStatePayload {
            session,
            participants,
            speaking_user_ids,
            relay_viewer_count,
            is_relay_tree_active,
            device_warning: self.voice.device_warning(),
        }
    }

    fn build_my_voice_wire_state(&self, space_id: &str, session: Option<&ActiveVoiceSession>) -> Option<VoiceParticipantState> {
        let net = self.net_node()?;
        Some(VoiceParticipantState {
            space_id: SpaceId(space_id.to_string()),
            channel_id: session.map(|s| ChannelId(s.channel_id.clone())),
            user_id: self.identity.user_id(),
            muted: session.is_some_and(|s| s.muted),
            deafened: session.is_some_and(|s| s.deafened),
            sharing_screen: session.is_some_and(|s| s.sharing_screen),
            camera_on: session.is_some_and(|s| s.camera_on),
            stream_title: session.and_then(|s| s.stream_title.clone()),
            peer_hint: net.local_peer_hint(),
        })
    }

    pub fn update_local_voice_participant_cache(&self, session: Option<&ActiveVoiceSession>) {
        let my_hex = self.identity.user_id().to_hex();
        if let Ok(mut map) = self.voice_participants.lock() {
            if let Some(s) = session {
                map.insert(
                    my_hex.clone(),
                    VoiceParticipantPayload {
                        space_id: s.space_id.clone(),
                        channel_id: Some(s.channel_id.clone()),
                        user_id: my_hex,
                        muted: s.muted,
                        deafened: s.deafened,
                        sharing_screen: s.sharing_screen,
                        camera_on: s.camera_on,
                        stream_title: s.stream_title.clone(),
                    },
                );
            } else {
                map.remove(&my_hex);
            }
        }
    }

    pub async fn join_voice_channel(
        self: &Arc<Self>,
        space_id: &str,
        channel_id: &str,
    ) -> Result<VoiceStatePayload> {
        let sp = SpaceId(space_id.to_string());
        self.require_permission(&sp, permissions::CONNECT_VOICE, "Connect Voice")?;

        let ch_bitrate = self
            .db
            .list_channels(&sp)?
            .into_iter()
            .find(|c| c.id.0 == channel_id)
            .map(|c| c.bitrate_kbps)
            .unwrap_or(384);

        let mut cfg = self.config.lock().unwrap().clone();
        let target_bitrate = cfg.audio.opus_bitrate_kbps.min(ch_bitrate.max(384)).clamp(32, 384);
        let mut snap = voice_settings_from_config(&cfg);
        snap.opus_bitrate_kbps = target_bitrate;
        self.voice.update_settings(snap);

        let prev_muted = self.active_voice.lock().ok().and_then(|g| g.as_ref().map(|s| s.muted)).unwrap_or(false);
        let prev_deafened = self.active_voice.lock().ok().and_then(|g| g.as_ref().map(|s| s.deafened)).unwrap_or(false);
        self.voice.set_muted(prev_muted);
        self.voice.set_deafened(prev_deafened);

        let session = ActiveVoiceSession {
            space_id: space_id.to_string(),
            channel_id: channel_id.to_string(),
            muted: prev_muted,
            deafened: prev_deafened,
            sharing_screen: false,
            camera_on: false,
            stream_title: None,
            watching_broadcaster: None,
        };
        *self.active_voice.lock().unwrap() = Some(session.clone());
        self.update_local_voice_participant_cache(Some(&session));

        let net_opt = self.net_node();
        let sp_clone = sp.clone();
        let db_clone = self.db.clone();
        let rt = tokio::runtime::Handle::current();
        let _ = self.voice.start(
            self.identity.user_id(),
            space_id.to_string(),
            channel_id.to_string(),
            move |pkt| {
                if let Some(ref net) = net_opt {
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

        let sounds_on = cfg.general.custom_sounds_enabled;
        self.sound_player
            .play(SoundCue::VoiceJoin, &chudcord_core::theme::ThemeSounds::default(), sounds_on);

        if let Some(net) = self.net_node() {
            if let Some(ws) = self.build_my_voice_wire_state(space_id, Some(&session)) {
                net.broadcast_voice_presence(ws).await;
            }
        }

        // Trigger Personalized Entrance Sound (per-server override or global default)
        let entrance = cfg
            .audio
            .server_entrance_sounds
            .get(space_id)
            .cloned()
            .or_else(|| cfg.audio.entrance_sound.take());
        if let Some(sound_id) = entrance {
            if !sound_id.is_empty() && sound_id != "none" {
                let b = Arc::clone(self);
                tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(260)).await;
                    let _ = b.play_soundboard_clip(&sound_id, true, false).await;
                });
            }
        }

        Ok(self.voice_state_payload())
    }

    pub async fn leave_voice_channel(&self) -> Result<VoiceStatePayload> {
        let prev = self.active_voice.lock().unwrap().take();
        self.screen.stop();
        self.webcam.stop();
        self.voice.stop();
        self.update_local_voice_participant_cache(None);
        if let Some(net) = self.net_node() {
            net.clear_broadcaster_viewers();
            if let Some(ref p) = prev {
                if let Some(ws) = self.build_my_voice_wire_state(&p.space_id, None) {
                    net.broadcast_voice_presence(ws).await;
                }
            }
        }
        let sounds_on = self.config.lock().unwrap().general.custom_sounds_enabled;
        self.sound_player
            .play(SoundCue::VoiceLeave, &chudcord_core::theme::ThemeSounds::default(), sounds_on);
        Ok(self.voice_state_payload())
    }

    pub fn resolve_video_bg_mode(&self, mode: &str, custom_blob: Option<&str>) -> VideoBackgroundMode {
        match mode {
            "blur" => VideoBackgroundMode::Blur,
            "studio-dark" | "aurora" | "gradient-aurora" | "sunset" | "cyber" | "cyber-grid"
            | "cozy" | "cozy-desk" | "midnight" | "midnight-blur" => {
                VideoBackgroundMode::Preset(mode.to_string())
            }
            "custom" => {
                if let Some(hash_str) = custom_blob.filter(|s| !s.is_empty()) {
                    if let Ok(bytes) = self.blobs.get_bytes(&BlobHash(hash_str.to_string())) {
                        if let Ok(img) = image::load_from_memory(&bytes) {
                            let rgba = img.to_rgba8();
                            return VideoBackgroundMode::CustomImage {
                                width: rgba.width(),
                                height: rgba.height(),
                                rgba: Arc::new(rgba.into_raw()),
                            };
                        }
                    }
                }
                VideoBackgroundMode::Blur
            }
            _ => VideoBackgroundMode::None,
        }
    }

    pub async fn upsert_soundboard_clip(
        &self,
        space_id: &str,
        clip_id: Option<String>,
        name: String,
        emoji: String,
        blob_hash: String,
        mime: String,
        duration_ms: u32,
        volume_pct: u16,
    ) -> Result<SoundboardClip> {
        let sp = SpaceId(space_id.to_string());
        self.require_permission(&sp, permissions::MANAGE_EXPRESSIONS, "Manage Expressions")?;
        let trimmed = name.trim();
        if trimmed.is_empty() {
            anyhow::bail!("soundboard clip name cannot be empty");
        }
        let clip = SoundboardClip {
            id: clip_id
                .filter(|s| !s.is_empty())
                .map(SoundboardClipId)
                .unwrap_or_else(SoundboardClipId::new),
            space_id: sp.clone(),
            name: trimmed.to_string(),
            emoji: if emoji.trim().is_empty() { "🔊".into() } else { emoji.trim().to_string() },
            blob_hash: BlobHash(blob_hash),
            mime,
            duration_ms,
            volume_pct: volume_pct.min(200),
            created_by: self.identity.user_id(),
            created_at_ms: Utc::now().timestamp_millis(),
        };
        self.apply_and_broadcast(
            &sp,
            EventPayload::SoundboardClipUpserted { clip: clip.clone() },
        )
        .await?;
        Ok(clip)
    }

    pub async fn delete_soundboard_clip(&self, space_id: &str, clip_id: &str) -> Result<()> {
        let sp = SpaceId(space_id.to_string());
        self.require_permission(&sp, permissions::MANAGE_EXPRESSIONS, "Manage Expressions")?;
        self.apply_and_broadcast(
            &sp,
            EventPayload::SoundboardClipDeleted {
                clip_id: SoundboardClipId(clip_id.to_string()),
            },
        )
        .await?;
        Ok(())
    }

    pub async fn play_soundboard_clip(
        &self,
        clip_id_or_preset: &str,
        is_entrance: bool,
        preview_only: bool,
    ) -> Result<Option<SoundboardPlayedPayload>> {
        let maybe_clip = self
            .db
            .list_all_soundboard_clips()?
            .into_iter()
            .find(|c| c.id.0 == clip_id_or_preset);

        let (clip_id, clip_name, emoji, blob_hash, volume_pct, pcm) = match maybe_clip {
            Some(c) => {
                if !self.blobs.exists(&c.blob_hash) {
                    if let Some(net) = self.net_node() {
                        let _ = net.fetch_media_blob(&c.space_id, &c.blob_hash).await;
                    }
                }
                let bytes = self.blobs.get_bytes(&c.blob_hash)?;
                let (decoded, _) = decode_audio_to_stereo_48k(&bytes)?;
                (
                    c.id.0,
                    c.name,
                    c.emoji,
                    Some(c.blob_hash),
                    c.volume_pct,
                    decoded,
                )
            }
            None => {
                let pcm = synthesize_entrance_pcm(clip_id_or_preset);
                let label = match clip_id_or_preset {
                    "fanfare" => "Fanfare",
                    "pop" => "Pop",
                    "cyber" => "Cyber Ping",
                    _ => "Chime",
                };
                (
                    clip_id_or_preset.to_string(),
                    label.to_string(),
                    "🔔".to_string(),
                    None,
                    100u16,
                    pcm,
                )
            }
        };

        let gain = (volume_pct as f32) / 100.0;
        self.voice.inject_soundboard_pcm(&pcm, gain);

        // If outside a voice call (previewing in Settings), trigger a gentle cue so user hears feedback.
        if preview_only || !self.voice.is_running() {
            let sounds_on = self.config.lock().unwrap().general.custom_sounds_enabled;
            self.sound_player.play(
                SoundCue::VoiceJoin,
                &chudcord_core::theme::ThemeSounds::default(),
                sounds_on,
            );
        }

        if preview_only {
            return Ok(None);
        }

        let session = self.active_voice.lock().ok().and_then(|g| g.clone());
        let Some(sess) = session else {
            return Ok(None);
        };
        if let Some(net) = self.net_node() {
            net.broadcast_soundboard_played(
                SpaceId(sess.space_id.clone()),
                ChannelId(sess.channel_id.clone()),
                clip_id.clone(),
                clip_name.clone(),
                emoji.clone(),
                blob_hash,
                volume_pct,
                is_entrance,
            )
            .await;
        }
        Ok(Some(SoundboardPlayedPayload {
            space_id: sess.space_id,
            channel_id: sess.channel_id,
            user_id: self.identity.user_id().to_hex(),
            clip_id,
            clip_name,
            emoji,
            is_entrance,
        }))
    }

    pub fn save_clip(
        &self,
        trim_start_ms: Option<u64>,
        trim_end_ms: Option<u64>,
    ) -> Result<SavedClipPayload> {
        let exported = self.clips.export_clip(trim_start_ms, trim_end_ms)?;
        let hash = self.blobs.put_bytes(&exported.bytes)?;
        let stamp = Utc::now().format("%Y%m%d-%H%M%S");
        let filename = format!("chudcord-clip-{stamp}.{}", exported.extension);
        Ok(SavedClipPayload {
            hash: hash.0,
            filename,
            mime: exported.mime.to_string(),
            size_bytes: exported.bytes.len() as u64,
            duration_ms: exported.duration_ms,
            width: exported.width,
            height: exported.height,
            frame_count: exported.frame_count,
            has_audio: exported.has_audio,
        })
    }

    // -------------------------------------------------------------------------
    // Global Custom Emojis, Stickers & Streaming Blob Ingestion
    // -------------------------------------------------------------------------

    pub fn ingest_file_path(&self, path: &Path) -> Result<StagedAttachment> {
        let (hash, size_bytes) = self.blobs.put_file_streaming(path)?;
        let header = self
            .blobs
            .read_header_bytes(&hash, 4096)
            .unwrap_or_default();
        let mime = sniff_mime(&header).to_string();
        let animated = is_animated_image(&header);
        let filename = path
            .file_name()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("attachment")
            .to_string();
        Ok(StagedAttachment {
            hash: hash.0,
            filename,
            mime,
            size_bytes,
            animated,
        })
    }

    pub fn save_remix_image_bytes(
        &self,
        base64_data: &str,
        filename: &str,
    ) -> Result<StagedAttachment> {
        let payload = base64_data
            .split_once(",")
            .map(|(_, b)| b)
            .unwrap_or(base64_data)
            .trim();
        let bytes = BASE64_STD.decode(payload)?;
        let hash = self.blobs.put_bytes(&bytes)?;
        let mime = sniff_mime(&bytes).to_string();
        let animated = is_animated_image(&bytes);
        let clean_name = if filename.trim().is_empty() {
            "remix.png".to_string()
        } else {
            filename.trim().to_string()
        };
        Ok(StagedAttachment {
            hash: hash.0,
            filename: clean_name,
            mime,
            size_bytes: bytes.len() as u64,
            animated,
        })
    }

    pub async fn upsert_custom_emoji(
        &self,
        space_id: &str,
        emoji_id: Option<String>,
        name: String,
        blob_hash: String,
        mime: String,
        animated: bool,
    ) -> Result<CustomEmoji> {
        let sp = SpaceId(space_id.to_string());
        self.require_permission(&sp, permissions::MANAGE_EXPRESSIONS, "Manage Expressions")?;
        let clean: String = name
            .trim()
            .trim_matches(':')
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' {
                    c.to_ascii_lowercase()
                } else {
                    '_'
                }
            })
            .collect();
        if clean.is_empty() {
            anyhow::bail!("emoji name cannot be empty");
        }
        let emoji = CustomEmoji {
            id: emoji_id
                .filter(|s| !s.is_empty())
                .map(EmojiId)
                .unwrap_or_else(EmojiId::new),
            space_id: sp.clone(),
            name: clean,
            blob_hash: BlobHash(blob_hash),
            mime,
            animated,
            created_by: self.identity.user_id(),
            created_at_ms: Utc::now().timestamp_millis(),
        };
        self.apply_and_broadcast(
            &sp,
            EventPayload::CustomEmojiUpserted {
                emoji: emoji.clone(),
            },
        )
        .await?;
        Ok(emoji)
    }

    pub async fn delete_custom_emoji(&self, space_id: &str, emoji_id: &str) -> Result<()> {
        let sp = SpaceId(space_id.to_string());
        self.require_permission(&sp, permissions::MANAGE_EXPRESSIONS, "Manage Expressions")?;
        self.apply_and_broadcast(
            &sp,
            EventPayload::CustomEmojiDeleted {
                emoji_id: EmojiId(emoji_id.to_string()),
            },
        )
        .await?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn upsert_custom_sticker(
        &self,
        space_id: &str,
        sticker_id: Option<String>,
        name: String,
        description: String,
        tags: String,
        blob_hash: String,
        mime: String,
        animated: bool,
    ) -> Result<CustomSticker> {
        let sp = SpaceId(space_id.to_string());
        self.require_permission(&sp, permissions::MANAGE_EXPRESSIONS, "Manage Expressions")?;
        let trimmed = name.trim();
        if trimmed.is_empty() {
            anyhow::bail!("sticker name cannot be empty");
        }
        let sticker = CustomSticker {
            id: sticker_id
                .filter(|s| !s.is_empty())
                .map(StickerId)
                .unwrap_or_else(StickerId::new),
            space_id: sp.clone(),
            name: trimmed.to_string(),
            description: description.trim().to_string(),
            tags: tags.trim().to_string(),
            blob_hash: BlobHash(blob_hash),
            mime,
            animated,
            created_by: self.identity.user_id(),
            created_at_ms: Utc::now().timestamp_millis(),
        };
        self.apply_and_broadcast(
            &sp,
            EventPayload::CustomStickerUpserted {
                sticker: sticker.clone(),
            },
        )
        .await?;
        Ok(sticker)
    }

    pub async fn delete_custom_sticker(&self, space_id: &str, sticker_id: &str) -> Result<()> {
        let sp = SpaceId(space_id.to_string());
        self.require_permission(&sp, permissions::MANAGE_EXPRESSIONS, "Manage Expressions")?;
        self.apply_and_broadcast(
            &sp,
            EventPayload::CustomStickerDeleted {
                sticker_id: StickerId(sticker_id.to_string()),
            },
        )
        .await?;
        Ok(())
    }

    /// Automatically pull missing branding, avatar, banner, emoji, sticker, and small image blobs from space peers.
    pub async fn auto_fetch_space_media(&self, space_id: &SpaceId) {
        let Some(net) = self.net_node() else {
            return;
        };
        let mut missing: Vec<BlobHash> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        let mut push_missing = |h: &Option<BlobHash>| {
            if let Some(bh) = h {
                if !bh.0.is_empty() && !self.blobs.exists(bh) && seen.insert(bh.0.clone()) {
                    missing.push(bh.clone());
                }
            }
        };

        if let Ok(Some(space)) = self.db.get_space(space_id) {
            push_missing(&space.icon_blob);
            push_missing(&space.banner_blob);
            push_missing(&space.splash_blob);
        }
        let profiles = self.db.list_profiles().unwrap_or_default();
        if let Ok(members) = self.db.list_members(space_id) {
            for m in members {
                push_missing(&m.space_avatar_blob);
                push_missing(&m.space_banner_blob);
                if let Some(p) = profiles.get(&m.user_id) {
                    push_missing(&p.avatar_blob);
                    push_missing(&p.banner_blob);
                }
            }
        }
        if let Ok(emojis) = self.db.list_custom_emojis(Some(space_id)) {
            for e in emojis {
                let opt = Some(e.blob_hash);
                push_missing(&opt);
            }
        }
        if let Ok(stickers) = self.db.list_custom_stickers(Some(space_id)) {
            for s in stickers {
                let opt = Some(s.blob_hash);
                push_missing(&opt);
            }
        }
        if let Ok(clips) = self.db.list_soundboard_clips(space_id) {
            for c in clips {
                let opt = Some(c.blob_hash);
                push_missing(&opt);
            }
        }
        if let Ok(channels) = self.db.list_channels(space_id) {
            for ch in channels {
                if matches!(ch.kind, ChannelKind::Text | ChannelKind::Thread | ChannelKind::Forum) {
                    if let Ok(msgs) = self.db.list_messages(&ch.id, 100) {
                        for msg in msgs {
                            for att in msg.attachments {
                                if att.is_image() && att.size_bytes <= 16 * 1024 * 1024 {
                                    let opt = Some(att.hash);
                                    push_missing(&opt);
                                }
                            }
                        }
                    }
                }
            }
        }

        for hash in missing {
            let _ = net.fetch_media_blob(space_id, &hash).await;
        }
    }

    /// Resolve a `chudblob://localhost/<blake3_hex>` request with HTTP Range streaming and MIME sniffing.
    pub fn resolve_blob_http(
        &self,
        raw_path: &str,
        range_header: Option<&str>,
    ) -> Result<(u16, Vec<u8>, &'static str, Option<String>, u64), String> {
        let without_query = raw_path.split('?').next().unwrap_or(raw_path);
        let cleaned = without_query.trim_matches('/');
        if cleaned.is_empty() {
            return Err("empty blob hash".into());
        }
        let hash = BlobHash(cleaned.to_string());
        let total_len = self.blobs.blob_size(&hash).map_err(|e| e.to_string())?;
        let header = self
            .blobs
            .read_header_bytes(&hash, 4096)
            .unwrap_or_default();
        let mime = sniff_mime(&header);

        if let Some(raw_range) = range_header {
            if let Some(spec) = raw_range.trim().strip_prefix("bytes=") {
                if total_len == 0 {
                    return Ok((200, Vec::new(), mime, None, 0));
                }
                let first = spec.split(',').next().unwrap_or("").trim();
                let (s_part, e_part) = first.split_once('-').unwrap_or((first, ""));
                let start = s_part.parse::<u64>().unwrap_or(0).min(total_len - 1);
                let parsed_end = if e_part.is_empty() {
                    total_len - 1
                } else {
                    e_part.parse::<u64>().unwrap_or(total_len - 1)
                };
                let max_slice = 4 * 1024 * 1024u64;
                let end = parsed_end.min(total_len - 1).min(start + max_slice - 1);
                let len = (end - start + 1) as usize;
                let bytes = self
                    .blobs
                    .read_byte_range(&hash, start, len)
                    .map_err(|e| e.to_string())?;
                let content_range = format!("bytes {start}-{end}/{total_len}");
                return Ok((206, bytes, mime, Some(content_range), total_len));
            }
        }

        let max_full = 64 * 1024 * 1024u64;
        if total_len <= max_full {
            let bytes = self.blobs.get_bytes(&hash).map_err(|e| e.to_string())?;
            Ok((200, bytes, mime, None, total_len))
        } else {
            let slice_len = 4 * 1024 * 1024usize;
            let bytes = self
                .blobs
                .read_byte_range(&hash, 0, slice_len)
                .map_err(|e| e.to_string())?;
            let end = (bytes.len() as u64).saturating_sub(1);
            let content_range = format!("bytes 0-{end}/{total_len}");
            Ok((206, bytes, mime, Some(content_range), total_len))
        }
    }

    /// Resolve a `chudblob://localhost/<blake3_hex>` asset request with MIME sniffing.
    pub fn resolve_blob_response(&self, hash_hex: &str) -> Result<(Vec<u8>, &'static str), String> {
        let (_, bytes, mime, _, _) = self.resolve_blob_http(hash_hex, None)?;
        Ok((bytes, mime))
    }
}

fn map_err<E: std::fmt::Display>(err: E) -> String {
    err.to_string()
}

fn voice_settings_from_config(cfg: &AppConfig) -> VoiceSettingsSnapshot {
    VoiceSettingsSnapshot {
        input_device: cfg.audio.input_device.clone(),
        output_device: cfg.audio.output_device.clone(),
        input_volume: cfg.audio.input_volume,
        output_volume: cfg.audio.output_volume,
        stream_volume: cfg.audio.stream_volume,
        vad_threshold_db: cfg.audio.vad_threshold_db,
        push_to_talk: cfg.audio.push_to_talk,
        rnnoise_enabled: cfg.audio.rnnoise_enabled,
        opus_bitrate_kbps: cfg.audio.opus_bitrate_kbps,
    }
}

fn url_decode_simple(raw: &str) -> String {
    let mut out = Vec::with_capacity(raw.len());
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex_str) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex_str, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

// =============================================================================
// Tauri IPC Commands (100% Real Rust SQLite + Ed25519 + Live Iroh P2P)
// =============================================================================

#[tauri::command]
fn get_bootstrap_state(state: State<'_, Arc<AppBackend>>) -> Result<BootstrapState, String> {
    state.bootstrap_state().map_err(map_err)
}

#[tauri::command]
fn get_space_snapshot(
    state: State<'_, Arc<AppBackend>>,
    space_id: String,
) -> Result<SpaceSnapshot, String> {
    state.space_snapshot(&SpaceId(space_id)).map_err(map_err)
}

#[tauri::command]
fn list_channel_messages(
    state: State<'_, Arc<AppBackend>>,
    channel_id: String,
    limit: usize,
) -> Result<Vec<ChatMessage>, String> {
    state
        .db
        .list_messages(&ChannelId(channel_id), limit.clamp(1, 1000))
        .map_err(map_err)
}

#[tauri::command]
async fn send_message_local(
    state: State<'_, Arc<AppBackend>>,
    space_id: String,
    channel_id: String,
    content: String,
    reply_to: Option<String>,
    attachments: Option<Vec<AttachmentRef>>,
) -> Result<ChatMessage, String> {
    state
        .send_message(&space_id, &channel_id, content, reply_to, attachments)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn edit_message(
    state: State<'_, Arc<AppBackend>>,
    space_id: String,
    message_id: String,
    new_content: String,
) -> Result<(), String> {
    state
        .edit_message(&space_id, &message_id, new_content)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn delete_message(
    state: State<'_, Arc<AppBackend>>,
    space_id: String,
    message_id: String,
) -> Result<(), String> {
    state
        .delete_message(&space_id, &message_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn toggle_pin_message(
    state: State<'_, Arc<AppBackend>>,
    space_id: String,
    message_id: String,
    pinned: bool,
) -> Result<(), String> {
    state
        .toggle_pin_message(&space_id, &message_id, pinned)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn toggle_reaction_local(
    state: State<'_, Arc<AppBackend>>,
    space_id: String,
    message_id: String,
    emoji: String,
    is_super: bool,
) -> Result<(), String> {
    state
        .toggle_reaction(&space_id, &message_id, &emoji, is_super)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn send_typing(
    state: State<'_, Arc<AppBackend>>,
    space_id: String,
    channel_id: String,
) -> Result<(), String> {
    state.send_typing(&space_id, &channel_id).await.map_err(map_err)
}

#[tauri::command]
async fn create_poll(
    state: State<'_, Arc<AppBackend>>,
    space_id: String,
    channel_id: String,
    question: String,
    options: Vec<PollOption>,
    allow_multiselect: bool,
    duration_hours: Option<u32>,
) -> Result<Poll, String> {
    state
        .create_poll(
            &space_id,
            &channel_id,
            question,
            options,
            allow_multiselect,
            duration_hours,
        )
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn vote_poll(
    state: State<'_, Arc<AppBackend>>,
    space_id: String,
    poll_id: String,
    option_indices: Vec<usize>,
) -> Result<(), String> {
    state
        .vote_poll(&space_id, &poll_id, option_indices)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn create_space_local(
    state: State<'_, Arc<AppBackend>>,
    name: String,
    description: String,
    vanity_slug: Option<String>,
) -> Result<Space, String> {
    state
        .create_space(&name, &description, vanity_slug)
        .await
        .map_err(map_err)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn update_space(
    state: State<'_, Arc<AppBackend>>,
    space_id: String,
    name: String,
    description: String,
    vanity_slug: Option<String>,
    icon_blob: Option<String>,
    banner_blob: Option<String>,
    splash_blob: Option<String>,
) -> Result<Space, String> {
    state
        .update_space(
            &space_id,
            name,
            description,
            vanity_slug,
            icon_blob,
            banner_blob,
            splash_blob,
        )
        .await
        .map_err(map_err)
}

#[tauri::command]
fn leave_space(state: State<'_, Arc<AppBackend>>, space_id: String) -> Result<(), String> {
    state.leave_space(&space_id).map_err(map_err)
}

#[tauri::command]
async fn generate_invite_ticket(
    state: State<'_, Arc<AppBackend>>,
    space_id: String,
    vanity_slug: Option<String>,
) -> Result<String, String> {
    state
        .generate_invite_ticket(&space_id, vanity_slug)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn join_space_by_ticket(
    state: State<'_, Arc<AppBackend>>,
    raw_ticket: String,
) -> Result<Space, String> {
    state.join_space_by_ticket(&raw_ticket).await.map_err(map_err)
}

#[tauri::command]
async fn create_channel_local(
    state: State<'_, Arc<AppBackend>>,
    space_id: String,
    name: String,
    kind: String,
    topic: Option<String>,
    category_id: Option<String>,
    bitrate_kbps: Option<u32>,
) -> Result<Channel, String> {
    state
        .create_channel(&space_id, &name, &kind, topic, category_id, bitrate_kbps)
        .await
        .map_err(map_err)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn update_channel(
    state: State<'_, Arc<AppBackend>>,
    space_id: String,
    channel_id: String,
    name: String,
    topic: String,
    category_id: Option<String>,
    position: i32,
    bitrate_kbps: u32,
) -> Result<Channel, String> {
    state
        .update_channel(
            &space_id,
            &channel_id,
            name,
            topic,
            category_id,
            position,
            bitrate_kbps,
        )
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn delete_channel(
    state: State<'_, Arc<AppBackend>>,
    space_id: String,
    channel_id: String,
) -> Result<(), String> {
    state
        .delete_channel(&space_id, &channel_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn create_thread(
    state: State<'_, Arc<AppBackend>>,
    space_id: String,
    parent_channel_id: String,
    starter_message_id: Option<String>,
    name: String,
) -> Result<Channel, String> {
    state
        .create_thread(&space_id, &parent_channel_id, starter_message_id, &name)
        .await
        .map_err(map_err)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn upsert_guild_role(
    state: State<'_, Arc<AppBackend>>,
    space_id: String,
    role_id: Option<String>,
    name: String,
    color_rgb: u32,
    hoisted: bool,
    position: i32,
    permissions_mask: u64,
    mentionable: bool,
) -> Result<GuildRole, String> {
    state
        .upsert_guild_role(
            &space_id,
            role_id,
            name,
            color_rgb,
            hoisted,
            position,
            permissions_mask,
            mentionable,
        )
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn delete_guild_role(
    state: State<'_, Arc<AppBackend>>,
    space_id: String,
    role_id: String,
) -> Result<(), String> {
    state
        .delete_guild_role(&space_id, &role_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn set_member_guild_roles(
    state: State<'_, Arc<AppBackend>>,
    space_id: String,
    target_user_id: String,
    role_ids: Vec<String>,
) -> Result<(), String> {
    state
        .set_member_guild_roles(&space_id, &target_user_id, role_ids)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn kick_member(
    state: State<'_, Arc<AppBackend>>,
    space_id: String,
    target_user_id: String,
) -> Result<(), String> {
    state
        .kick_member(&space_id, &target_user_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
fn generate_friend_ticket(state: State<'_, Arc<AppBackend>>) -> Result<String, String> {
    state.generate_friend_ticket().map_err(map_err)
}

#[tauri::command]
async fn add_friend_by_ticket(
    state: State<'_, Arc<AppBackend>>,
    raw_ticket: String,
) -> Result<Space, String> {
    state.add_friend_by_ticket(&raw_ticket).await.map_err(map_err)
}

#[tauri::command]
async fn start_dm_with_user(
    state: State<'_, Arc<AppBackend>>,
    target_user_id: String,
) -> Result<Space, String> {
    state
        .start_dm_with_user(&target_user_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn create_group_dm(
    state: State<'_, Arc<AppBackend>>,
    name: String,
    member_user_ids: Vec<String>,
) -> Result<Space, String> {
    state
        .create_group_dm(&name, member_user_ids)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn update_profile_local(
    state: State<'_, Arc<AppBackend>>,
    profile: UserProfile,
) -> Result<UserProfile, String> {
    state.update_profile(profile).await.map_err(map_err)
}

#[tauri::command]
async fn update_space_member_profile(
    state: State<'_, Arc<AppBackend>>,
    space_id: String,
    member_profile: SpaceMemberProfile,
) -> Result<(), String> {
    state
        .update_space_member_profile(&space_id, member_profile)
        .await
        .map_err(map_err)
}

#[tauri::command]
fn update_config_local(
    state: State<'_, Arc<AppBackend>>,
    config: AppConfig,
) -> Result<AppConfig, String> {
    state.update_config(config).map_err(map_err)
}

#[tauri::command]
async fn sync_now(state: State<'_, Arc<AppBackend>>) -> Result<(), String> {
    if let Some(net) = state.net_node() {
        net.sync_all_spaces().await;
    }
    Ok(())
}

#[tauri::command]
fn list_audio_devices() -> AudioDevicesList {
    AudioDevicesList {
        inputs: VoiceEngine::list_input_devices_static(),
        outputs: VoiceEngine::list_output_devices_static(),
    }
}

#[tauri::command]
async fn pick_files_for_upload(
    state: State<'_, Arc<AppBackend>>,
    multiple: bool,
    filter_kind: Option<String>,
) -> Result<Vec<StagedAttachment>, String> {
    let mut dialog = rfd::AsyncFileDialog::new();
    if filter_kind.as_deref() == Some("image") {
        dialog = dialog.add_filter("Images", &["png", "gif", "webp", "apng", "jpg", "jpeg"]);
    } else if filter_kind.as_deref() == Some("audio") {
        dialog = dialog.add_filter("Audio", &["ogg", "mp3", "wav", "flac"]);
    }
    let paths: Vec<PathBuf> = if multiple {
        dialog
            .pick_files()
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|h| h.path().to_path_buf())
            .collect()
    } else {
        dialog
            .pick_file()
            .await
            .into_iter()
            .map(|h| h.path().to_path_buf())
            .collect()
    };
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    let backend = Arc::clone(state.inner());
    tokio::task::spawn_blocking(move || {
        let mut out = Vec::with_capacity(paths.len());
        for p in paths {
            out.push(backend.ingest_file_path(&p).map_err(map_err)?);
        }
        Ok(out)
    })
    .await
    .map_err(map_err)?
}

#[tauri::command]
async fn ingest_file_paths(
    state: State<'_, Arc<AppBackend>>,
    paths: Vec<String>,
) -> Result<Vec<StagedAttachment>, String> {
    let backend = Arc::clone(state.inner());
    tokio::task::spawn_blocking(move || {
        let mut out = Vec::with_capacity(paths.len());
        for raw in paths {
            let p = PathBuf::from(&raw);
            if p.is_file() {
                out.push(backend.ingest_file_path(&p).map_err(map_err)?);
            }
        }
        Ok(out)
    })
    .await
    .map_err(map_err)?
}

#[tauri::command]
async fn save_remix_image(
    state: State<'_, Arc<AppBackend>>,
    base64_data: String,
    filename: String,
) -> Result<StagedAttachment, String> {
    let backend = Arc::clone(state.inner());
    tokio::task::spawn_blocking(move || backend.save_remix_image_bytes(&base64_data, &filename).map_err(map_err))
        .await
        .map_err(map_err)?
}

#[tauri::command]
async fn save_blob_as(
    state: State<'_, Arc<AppBackend>>,
    hash: String,
    suggested_filename: String,
) -> Result<Option<String>, String> {
    let dest = rfd::AsyncFileDialog::new()
        .set_file_name(&suggested_filename)
        .save_file()
        .await
        .map(|h| h.path().to_path_buf());
    let Some(dest_path) = dest else {
        return Ok(None);
    };
    let backend = Arc::clone(state.inner());
    let dest_clone = dest_path.clone();
    tokio::task::spawn_blocking(move || {
        backend
            .blobs
            .export_blob_streaming(&BlobHash(hash), &dest_clone)
            .map_err(map_err)
    })
    .await
    .map_err(map_err)??;
    Ok(Some(dest_path.to_string_lossy().to_string()))
}

#[tauri::command]
async fn open_blob_in_system(
    state: State<'_, Arc<AppBackend>>,
    hash: String,
    filename: String,
) -> Result<(), String> {
    let safe_name: String = filename
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let short = &hash[..hash.len().min(8)];
    let target = std::env::temp_dir()
        .join("chudcord-open")
        .join(format!("{short}-{safe_name}"));
    let backend = Arc::clone(state.inner());
    let target_clone = target.clone();
    tokio::task::spawn_blocking(move || {
        backend
            .blobs
            .export_blob_streaming(&BlobHash(hash), &target_clone)
            .map_err(map_err)
    })
    .await
    .map_err(map_err)??;

    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("explorer.exe")
            .arg(&target)
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(&target).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(&target).spawn();
    }
    Ok(())
}

#[tauri::command]
fn check_blobs_local(
    state: State<'_, Arc<AppBackend>>,
    hashes: Vec<String>,
) -> BTreeMap<String, bool> {
    let mut map = BTreeMap::new();
    for h in hashes {
        let exists = state.blobs.exists(&BlobHash(h.clone()));
        map.insert(h, exists);
    }
    map
}

#[tauri::command]
async fn start_blob_download(
    state: State<'_, Arc<AppBackend>>,
    space_id: String,
    hash: String,
    filename: String,
    expected_size: Option<u64>,
) -> Result<(), String> {
    let Some(net) = state.net_node() else {
        return Err("P2P node is offline".into());
    };
    let sp = SpaceId(space_id);
    let bh = BlobHash(hash);
    tokio::spawn(async move {
        let _ = net
            .download_blob_resumable(&sp, &bh, filename, expected_size)
            .await;
    });
    Ok(())
}

#[tauri::command]
fn pause_blob_download(state: State<'_, Arc<AppBackend>>, hash: String) {
    if let Some(net) = state.net_node() {
        net.pause_blob_transfer(&BlobHash(hash));
    }
}

#[tauri::command]
fn cancel_blob_download(state: State<'_, Arc<AppBackend>>, hash: String) {
    if let Some(net) = state.net_node() {
        net.cancel_blob_transfer(&BlobHash(hash));
    } else {
        let bh = BlobHash(hash);
        state.blobs.remove_partial(&bh);
        let _ = state.db.delete_blob_transfer(&bh);
    }
}

#[tauri::command]
async fn upsert_custom_emoji(
    state: State<'_, Arc<AppBackend>>,
    space_id: String,
    emoji_id: Option<String>,
    name: String,
    blob_hash: String,
    mime: String,
    animated: bool,
) -> Result<CustomEmoji, String> {
    state
        .upsert_custom_emoji(&space_id, emoji_id, name, blob_hash, mime, animated)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn delete_custom_emoji(
    state: State<'_, Arc<AppBackend>>,
    space_id: String,
    emoji_id: String,
) -> Result<(), String> {
    state
        .delete_custom_emoji(&space_id, &emoji_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn upsert_custom_sticker(
    state: State<'_, Arc<AppBackend>>,
    space_id: String,
    sticker_id: Option<String>,
    name: String,
    description: String,
    tags: String,
    blob_hash: String,
    mime: String,
    animated: bool,
) -> Result<CustomSticker, String> {
    state
        .upsert_custom_sticker(
            &space_id,
            sticker_id,
            name,
            description,
            tags,
            blob_hash,
            mime,
            animated,
        )
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn delete_custom_sticker(
    state: State<'_, Arc<AppBackend>>,
    space_id: String,
    sticker_id: String,
) -> Result<(), String> {
    state
        .delete_custom_sticker(&space_id, &sticker_id)
        .await
        .map_err(map_err)
}

// -----------------------------------------------------------------------------
// Phase 5 Tauri IPC Commands (Voice, 4K60 Screen Share, Webcam, Clips, Soundboard)
// -----------------------------------------------------------------------------

#[tauri::command]
async fn join_voice_channel(
    state: State<'_, Arc<AppBackend>>,
    space_id: String,
    channel_id: String,
) -> Result<VoiceStatePayload, String> {
    Arc::clone(state.inner())
        .join_voice_channel(&space_id, &channel_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn leave_voice_channel(
    state: State<'_, Arc<AppBackend>>,
) -> Result<VoiceStatePayload, String> {
    state.leave_voice_channel().await.map_err(map_err)
}

#[tauri::command]
async fn set_voice_mute(
    state: State<'_, Arc<AppBackend>>,
    muted: bool,
) -> Result<VoiceStatePayload, String> {
    state.voice.set_muted(muted);
    let updated = {
        let mut g = state.active_voice.lock().unwrap();
        if let Some(ref mut s) = *g {
            s.muted = muted;
        }
        g.clone()
    };
    state.update_local_voice_participant_cache(updated.as_ref());
    if let (Some(net), Some(s)) = (state.net_node(), updated.as_ref()) {
        if let Some(ws) = state.build_my_voice_wire_state(&s.space_id, Some(s)) {
            net.broadcast_voice_presence(ws).await;
        }
    }
    let sounds_on = state.config.lock().unwrap().general.custom_sounds_enabled;
    state.sound_player.play(
        if muted { SoundCue::Mute } else { SoundCue::Unmute },
        &chudcord_core::theme::ThemeSounds::default(),
        sounds_on,
    );
    Ok(state.voice_state_payload())
}

#[tauri::command]
async fn set_voice_deafen(
    state: State<'_, Arc<AppBackend>>,
    deafened: bool,
) -> Result<VoiceStatePayload, String> {
    state.voice.set_deafened(deafened);
    if deafened {
        state.voice.set_muted(true);
    }
    let updated = {
        let mut g = state.active_voice.lock().unwrap();
        if let Some(ref mut s) = *g {
            s.deafened = deafened;
            if deafened {
                s.muted = true;
            }
        }
        g.clone()
    };
    state.update_local_voice_participant_cache(updated.as_ref());
    if let (Some(net), Some(s)) = (state.net_node(), updated.as_ref()) {
        if let Some(ws) = state.build_my_voice_wire_state(&s.space_id, Some(s)) {
            net.broadcast_voice_presence(ws).await;
        }
    }
    let sounds_on = state.config.lock().unwrap().general.custom_sounds_enabled;
    state.sound_player.play(
        if deafened { SoundCue::Deafen } else { SoundCue::Undeafen },
        &chudcord_core::theme::ThemeSounds::default(),
        sounds_on,
    );
    Ok(state.voice_state_payload())
}

#[tauri::command]
fn set_ptt_pressed(state: State<'_, Arc<AppBackend>>, pressed: bool) {
    state.voice.set_ptt_pressed(pressed);
}

#[tauri::command]
fn set_rnnoise(state: State<'_, Arc<AppBackend>>, enabled: bool) -> Result<(), String> {
    let mut cfg = state.config.lock().unwrap().clone();
    cfg.audio.rnnoise_enabled = enabled;
    state.update_config(cfg).map(|_| ()).map_err(map_err)
}

#[tauri::command]
fn set_peer_volume(
    state: State<'_, Arc<AppBackend>>,
    user_id: String,
    gain: f32,
) -> Result<(), String> {
    let uid = UserId::from_hex(&user_id).map_err(map_err)?;
    state.voice.set_peer_volume(uid, gain);
    Ok(())
}

#[tauri::command]
fn set_peer_muted(
    state: State<'_, Arc<AppBackend>>,
    user_id: String,
    muted: bool,
) -> Result<(), String> {
    let uid = UserId::from_hex(&user_id).map_err(map_err)?;
    state.voice.set_peer_muted(uid, muted);
    Ok(())
}

#[tauri::command]
fn set_mic_test(state: State<'_, Arc<AppBackend>>, enabled: bool) -> Result<(), String> {
    if enabled {
        state.voice.start_mic_test().map_err(map_err)
    } else {
        state.voice.stop_mic_test();
        Ok(())
    }
}

#[tauri::command]
fn get_voice_state(state: State<'_, Arc<AppBackend>>) -> VoiceStatePayload {
    state.voice_state_payload()
}

#[tauri::command]
async fn list_capture_sources(
    state: State<'_, Arc<AppBackend>>,
) -> Result<Vec<CaptureSourcePayload>, String> {
    let backend = Arc::clone(state.inner());
    tokio::task::spawn_blocking(move || {
        let thumbs = ScreenShareEngine::capture_source_jpeg_thumbnails();
        let mut cache = backend.thumbnail_cache.lock().unwrap();
        cache.clear();
        let mut out = Vec::with_capacity(thumbs.len());
        for (info, jpg) in thumbs {
            let safe_key = info.id.replace(':', "_");
            cache.insert(safe_key.clone(), jpg);
            out.push(CaptureSourcePayload {
                id: info.id,
                title: info.title,
                app_name: info.app_name,
                is_monitor: info.is_monitor,
                width: info.width,
                height: info.height,
                thumb_url: format!("chudmedia://localhost/thumb/{safe_key}"),
            });
        }
        out
    })
    .await
    .map_err(map_err)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn start_screen_share(
    state: State<'_, Arc<AppBackend>>,
    source_id: String,
    width: u32,
    height: u32,
    fps: u32,
    capture_system_audio: bool,
    stream_title: Option<String>,
) -> Result<VoiceStatePayload, String> {
    let sess = state
        .active_voice
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| "Join a voice channel before sharing your screen".to_string())?;
    state
        .require_permission(
            &SpaceId(sess.space_id.clone()),
            permissions::STREAM_VIDEO,
            "Stream Video",
        )
        .map_err(map_err)?;

    let preset = if width >= 640 && height >= 368 {
        VideoPreset::source_preset(width, height, fps)
    } else {
        VideoPreset::from_height_fps(height, fps)
    };

    let backend_cb = Arc::clone(state.inner());
    let net_opt = state.net_node();
    let sp_id = SpaceId(sess.space_id.clone());
    let rt = tokio::runtime::Handle::current();

    state
        .screen
        .start_share(
            state.identity.user_id(),
            sess.space_id.clone(),
            sess.channel_id.clone(),
            source_id,
            preset,
            capture_system_audio,
            move |outbound| match outbound {
                StreamOutboundPacket::Video(vpkt) => {
                    let fps_x10 = (vpkt.fps.min(600) * 10) as u16;
                    backend_cb.push_binary_video_frame("local:screen", &vpkt, fps_x10, preset.bitrate_kbps, 0);
                    if let Some(ref net) = net_opt {
                        let n = net.clone();
                        let s = sp_id.clone();
                        rt.spawn(async move {
                            n.broadcast_video_packet(&s, &vpkt).await;
                        });
                    }
                }
                StreamOutboundPacket::Audio(apkt) => {
                    if let Some(ref net) = net_opt {
                        let n = net.clone();
                        let s = sp_id.clone();
                        rt.spawn(async move {
                            n.broadcast_stream_audio(&s, &apkt).await;
                        });
                    }
                }
            },
        )
        .map_err(map_err)?;

    let updated = {
        let mut g = state.active_voice.lock().unwrap();
        if let Some(ref mut s) = *g {
            s.sharing_screen = true;
            s.stream_title = stream_title.filter(|t| !t.trim().is_empty()).or_else(|| {
                Some(format!("{}p {}fps", preset.height, preset.fps))
            });
        }
        g.clone()
    };
    state.update_local_voice_participant_cache(updated.as_ref());
    if let (Some(net), Some(s)) = (state.net_node(), updated.as_ref()) {
        if let Some(ws) = state.build_my_voice_wire_state(&s.space_id, Some(s)) {
            net.broadcast_voice_presence(ws).await;
        }
    }
    Ok(state.voice_state_payload())
}

#[tauri::command]
async fn stop_screen_share(
    state: State<'_, Arc<AppBackend>>,
) -> Result<VoiceStatePayload, String> {
    state.screen.stop();
    if let Some(net) = state.net_node() {
        net.clear_broadcaster_viewers();
    }
    let updated = {
        let mut g = state.active_voice.lock().unwrap();
        if let Some(ref mut s) = *g {
            s.sharing_screen = false;
            s.stream_title = None;
        }
        g.clone()
    };
    state.update_local_voice_participant_cache(updated.as_ref());
    if let (Some(net), Some(s)) = (state.net_node(), updated.as_ref()) {
        if let Some(ws) = state.build_my_voice_wire_state(&s.space_id, Some(s)) {
            net.broadcast_voice_presence(ws).await;
        }
    }
    Ok(state.voice_state_payload())
}

#[tauri::command]
async fn watch_stream(
    state: State<'_, Arc<AppBackend>>,
    space_id: String,
    channel_id: String,
    broadcaster_user_id: String,
    watch: bool,
) -> Result<VoiceStatePayload, String> {
    let broadcaster = UserId::from_hex(&broadcaster_user_id).map_err(map_err)?;
    if let Some(net) = state.net_node() {
        let hint = net.peer_hint_for_user(broadcaster);
        if let Some(h) = hint {
            net.set_watch_stream(
                SpaceId(space_id),
                ChannelId(channel_id),
                broadcaster,
                h,
                watch,
            )
            .await;
        }
    }
    if let Ok(mut g) = state.active_voice.lock() {
        if let Some(ref mut s) = *g {
            s.watching_broadcaster = if watch { Some(broadcaster_user_id) } else { None };
        }
    }
    Ok(state.voice_state_payload())
}

#[tauri::command]
async fn list_cameras() -> Result<Vec<CameraDeviceInfo>, String> {
    tokio::task::spawn_blocking(WebcamEngine::list_cameras)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn start_camera(
    state: State<'_, Arc<AppBackend>>,
    camera_index: u32,
    preview_only: bool,
) -> Result<VoiceStatePayload, String> {
    let cfg = state.config.lock().unwrap().clone();
    let bg = state.resolve_video_bg_mode(
        &cfg.video.video_background,
        cfg.video.custom_background_blob.as_deref(),
    );
    let sess = state.active_voice.lock().unwrap().clone();
    let (sp_str, ch_str) = sess
        .as_ref()
        .map(|s| (s.space_id.clone(), s.channel_id.clone()))
        .unwrap_or_default();

    let (tw, th) = if preview_only { (640, 360) } else { (1280, 720) };
    let backend_cb = Arc::clone(state.inner());
    let net_opt = if preview_only { None } else { state.net_node() };
    let db_clone = state.db.clone();
    let sp_id = SpaceId(sp_str.clone());
    let rt = tokio::runtime::Handle::current();

    state
        .webcam
        .start(
            camera_index,
            bg,
            tw,
            th,
            state.identity.user_id(),
            sp_str,
            ch_str,
            move |pkt, fps_est, kbps_est| {
                let fps_x10 = (fps_est.clamp(0.0, 600.0) * 10.0) as u16;
                backend_cb.push_binary_video_frame("local:camera", &pkt, fps_x10, kbps_est, 0);
                if let Some(ref net) = net_opt {
                    let peers = db_clone.list_peer_hints(&sp_id).unwrap_or_default();
                    if !peers.is_empty() {
                        let n = net.clone();
                        let s = sp_id.clone();
                        rt.spawn(async move {
                            n.broadcast_camera_packet(&s, &peers, &pkt).await;
                        });
                    }
                }
            },
        )
        .map_err(map_err)?;

    if !preview_only {
        let updated = {
            let mut g = state.active_voice.lock().unwrap();
            if let Some(ref mut s) = *g {
                s.camera_on = true;
            }
            g.clone()
        };
        state.update_local_voice_participant_cache(updated.as_ref());
        if let (Some(net), Some(s)) = (state.net_node(), updated.as_ref()) {
            if let Some(ws) = state.build_my_voice_wire_state(&s.space_id, Some(s)) {
                net.broadcast_voice_presence(ws).await;
            }
        }
    }
    Ok(state.voice_state_payload())
}

#[tauri::command]
async fn stop_camera(state: State<'_, Arc<AppBackend>>) -> Result<VoiceStatePayload, String> {
    state.webcam.stop();
    let updated = {
        let mut g = state.active_voice.lock().unwrap();
        if let Some(ref mut s) = *g {
            s.camera_on = false;
        }
        g.clone()
    };
    state.update_local_voice_participant_cache(updated.as_ref());
    if let (Some(net), Some(s)) = (state.net_node(), updated.as_ref()) {
        if let Some(ws) = state.build_my_voice_wire_state(&s.space_id, Some(s)) {
            net.broadcast_voice_presence(ws).await;
        }
    }
    Ok(state.voice_state_payload())
}

#[tauri::command]
fn set_video_background(
    state: State<'_, Arc<AppBackend>>,
    mode: String,
    custom_blob_hash: Option<String>,
) -> Result<AppConfig, String> {
    let mut cfg = state.config.lock().unwrap().clone();
    cfg.video.video_background = mode.clone();
    if let Some(h) = custom_blob_hash {
        cfg.video.custom_background_blob = if h.is_empty() { None } else { Some(h) };
    }
    let saved = state.update_config(cfg).map_err(map_err)?;
    let bg = state.resolve_video_bg_mode(
        &saved.video.video_background,
        saved.video.custom_background_blob.as_deref(),
    );
    state.webcam.set_background(bg);
    Ok(saved)
}

#[tauri::command]
fn subscribe_video_stream(
    state: State<'_, Arc<AppBackend>>,
    stream_key: String,
    on_frame: TauriChannel<InvokeResponseBody>,
) {
    if let Ok(mut map) = state.video_channels.lock() {
        map.entry(stream_key.clone()).or_default().push(on_frame);
    }
    if stream_key == "local:screen" {
        state.screen.request_keyframe();
    } else if stream_key == "local:camera" {
        state.webcam.request_keyframe();
    }
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn upsert_soundboard_clip(
    state: State<'_, Arc<AppBackend>>,
    space_id: String,
    clip_id: Option<String>,
    name: String,
    emoji: String,
    blob_hash: String,
    mime: String,
    duration_ms: u32,
    volume_pct: u16,
) -> Result<SoundboardClip, String> {
    state
        .upsert_soundboard_clip(
            &space_id,
            clip_id,
            name,
            emoji,
            blob_hash,
            mime,
            duration_ms,
            volume_pct,
        )
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn delete_soundboard_clip(
    state: State<'_, Arc<AppBackend>>,
    space_id: String,
    clip_id: String,
) -> Result<(), String> {
    state
        .delete_soundboard_clip(&space_id, &clip_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn play_soundboard_clip(
    state: State<'_, Arc<AppBackend>>,
    clip_id_or_preset: String,
    is_entrance: bool,
    preview_only: bool,
) -> Result<Option<SoundboardPlayedPayload>, String> {
    state
        .play_soundboard_clip(&clip_id_or_preset, is_entrance, preview_only)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn save_clip(
    state: State<'_, Arc<AppBackend>>,
    trim_start_ms: Option<u64>,
    trim_end_ms: Option<u64>,
) -> Result<SavedClipPayload, String> {
    let backend = Arc::clone(state.inner());
    tokio::task::spawn_blocking(move || backend.save_clip(trim_start_ms, trim_end_ms).map_err(map_err))
        .await
        .map_err(map_err)?
}

pub fn run() {
    let _ = tracing_subscriber::fmt::try_init();
    let paths = AppPaths::default_system().expect("failed to resolve ChudCord data directory");
    let backend = Arc::new(AppBackend::open(paths).expect("failed to open ChudCord local backend"));
    let setup_backend = Arc::clone(&backend);

    tauri::Builder::default()
        .manage(backend)
        .setup(move |app| {
            let app_handle = app.handle().clone();
            if let Some(win) = app.get_webview_window("main") {
                let dnd_handle = app_handle.clone();
                win.on_window_event(move |ev| {
                    if let tauri::WindowEvent::DragDrop(dd) = ev {
                        match dd {
                            tauri::DragDropEvent::Enter { .. } => {
                                let _ = dnd_handle.emit("chudcord://files-drag-hover", true);
                            }
                            tauri::DragDropEvent::Leave => {
                                let _ = dnd_handle.emit("chudcord://files-drag-hover", false);
                            }
                            tauri::DragDropEvent::Drop { paths, .. } => {
                                let _ = dnd_handle.emit("chudcord://files-drag-hover", false);
                                let str_paths: Vec<String> = paths
                                    .iter()
                                    .filter_map(|p| p.to_str().map(String::from))
                                    .collect();
                                if !str_paths.is_empty() {
                                    let _ = dnd_handle.emit("chudcord://files-dropped", str_paths);
                                }
                            }
                            _ => {}
                        }
                    }
                });
            }
            let backend_ref = Arc::clone(&setup_backend);
            tauri::async_runtime::spawn(async move {
                let net = match backend_ref.start_net(RelayMode::Default).await {
                    Ok(n) => n,
                    Err(e) => {
                        let _ = app_handle.emit(
                            "chudcord://peer-error",
                            PeerErrorPayload {
                                context: "Iroh P2P startup".into(),
                                error: e.to_string(),
                            },
                        );
                        return;
                    }
                };
                let mut rx = net.subscribe();
                loop {
                    match rx.recv().await {
                        Ok(NetEvent::NodeOnline {
                            endpoint_id,
                            relay_url,
                        }) => {
                            let _ = app_handle.emit(
                                "chudcord://node-online",
                                NodeOnlinePayload {
                                    endpoint_id,
                                    relay_url,
                                },
                            );
                        }
                        Ok(NetEvent::SpaceSynced {
                            space_id,
                            new_events,
                            ..
                        }) => {
                            if let (Ok(spaces), Ok(profiles), Ok(snapshot)) = (
                                backend_ref.db.list_spaces(),
                                backend_ref.profiles_hex_map(),
                                backend_ref.space_snapshot(&space_id),
                            ) {
                                let custom_emojis =
                                    backend_ref.db.list_custom_emojis(None).unwrap_or_default();
                                let custom_stickers =
                                    backend_ref.db.list_custom_stickers(None).unwrap_or_default();
                                let soundboard_clips =
                                    backend_ref.db.list_all_soundboard_clips().unwrap_or_default();
                                let _ = app_handle.emit(
                                    "chudcord://space-synced",
                                    SpaceSyncedPayload {
                                        space_id: space_id.0.clone(),
                                        new_events,
                                        spaces,
                                        profiles,
                                        snapshot,
                                        custom_emojis,
                                        custom_stickers,
                                        soundboard_clips,
                                    },
                                );
                            }
                            let bf = Arc::clone(&backend_ref);
                            tokio::spawn(async move {
                                bf.auto_fetch_space_media(&space_id).await;
                            });
                        }
                        Ok(NetEvent::DmHandshakeReceived { dm_space_id, .. }) => {
                            if let (Ok(spaces), Ok(profiles), Ok(snapshot)) = (
                                backend_ref.db.list_spaces(),
                                backend_ref.profiles_hex_map(),
                                backend_ref.space_snapshot(&dm_space_id),
                            ) {
                                let custom_emojis =
                                    backend_ref.db.list_custom_emojis(None).unwrap_or_default();
                                let custom_stickers =
                                    backend_ref.db.list_custom_stickers(None).unwrap_or_default();
                                let soundboard_clips =
                                    backend_ref.db.list_all_soundboard_clips().unwrap_or_default();
                                let _ = app_handle.emit(
                                    "chudcord://dm-received",
                                    SpaceSyncedPayload {
                                        space_id: dm_space_id.0.clone(),
                                        new_events: 1,
                                        spaces,
                                        profiles,
                                        snapshot,
                                        custom_emojis,
                                        custom_stickers,
                                        soundboard_clips,
                                    },
                                );
                            }
                            let bf = Arc::clone(&backend_ref);
                            tokio::spawn(async move {
                                bf.auto_fetch_space_media(&dm_space_id).await;
                            });
                        }
                        Ok(NetEvent::GroupDmInvited { space_id, .. }) => {
                            if let (Ok(spaces), Ok(profiles), Ok(snapshot)) = (
                                backend_ref.db.list_spaces(),
                                backend_ref.profiles_hex_map(),
                                backend_ref.space_snapshot(&space_id),
                            ) {
                                let custom_emojis =
                                    backend_ref.db.list_custom_emojis(None).unwrap_or_default();
                                let custom_stickers =
                                    backend_ref.db.list_custom_stickers(None).unwrap_or_default();
                                let soundboard_clips =
                                    backend_ref.db.list_all_soundboard_clips().unwrap_or_default();
                                let _ = app_handle.emit(
                                    "chudcord://dm-received",
                                    SpaceSyncedPayload {
                                        space_id: space_id.0.clone(),
                                        new_events: 1,
                                        spaces,
                                        profiles,
                                        snapshot,
                                        custom_emojis,
                                        custom_stickers,
                                        soundboard_clips,
                                    },
                                );
                            }
                            let bf = Arc::clone(&backend_ref);
                            tokio::spawn(async move {
                                bf.auto_fetch_space_media(&space_id).await;
                            });
                        }
                        Ok(NetEvent::BlobFetched { hash }) => {
                            let _ = app_handle.emit(
                                "chudcord://blob-fetched",
                                BlobFetchedPayload { hash: hash.0 },
                            );
                        }
                        Ok(NetEvent::BlobProgress(ev)) => {
                            let _ = app_handle.emit("chudcord://blob-progress", ev);
                        }
                        Ok(NetEvent::TypingReceived {
                            space_id,
                            channel_id,
                            user_id,
                            typing_style,
                            custom_typing_text,
                        }) => {
                            if user_id != backend_ref.identity.user_id() {
                                let _ = app_handle.emit(
                                    "chudcord://typing",
                                    TypingEventPayload {
                                        space_id: space_id.0,
                                        channel_id: channel_id.0,
                                        user_id: user_id.to_hex(),
                                        typing_style,
                                        custom_typing_text,
                                    },
                                );
                            }
                        }
                        Ok(NetEvent::PeerPresenceUpdated { user_id, presence }) => {
                            let _ = app_handle.emit(
                                "chudcord://presence",
                                PresenceEventPayload {
                                    user_id: user_id.to_hex(),
                                    presence,
                                },
                            );
                        }
                        Ok(NetEvent::VoicePresenceUpdated(vs)) => {
                            let uid_hex = vs.user_id.to_hex();
                            if let Ok(mut map) = backend_ref.voice_participants.lock() {
                                if let Some(ch) = vs.channel_id {
                                    map.insert(
                                        uid_hex.clone(),
                                        VoiceParticipantPayload {
                                            space_id: vs.space_id.0,
                                            channel_id: Some(ch.0),
                                            user_id: uid_hex,
                                            muted: vs.muted,
                                            deafened: vs.deafened,
                                            sharing_screen: vs.sharing_screen,
                                            camera_on: vs.camera_on,
                                            stream_title: vs.stream_title,
                                        },
                                    );
                                } else {
                                    map.remove(&uid_hex);
                                }
                            }
                            let _ = app_handle.emit(
                                "chudcord://voice-state",
                                backend_ref.voice_state_payload(),
                            );
                        }
                        Ok(NetEvent::VideoPacketReady { packet, hop_count }) => {
                            let kind = if packet.is_webcam { "camera" } else { "screen" };
                            let stream_key = format!("remote:{}:{kind}", packet.broadcaster.to_hex());
                            let fps_x10 = (packet.fps.min(600) * 10) as u16;
                            backend_ref.push_binary_video_frame(
                                &stream_key,
                                &packet,
                                fps_x10,
                                0,
                                hop_count,
                            );
                        }
                        Ok(NetEvent::DecodedVideoFrameReady { frame, .. }) => {
                            if !frame.is_webcam && backend_ref.clips.is_enabled() {
                                backend_ref.clips.push_video_rgba(&frame.rgba, frame.width, frame.height);
                            }
                        }
                        Ok(NetEvent::StreamKeyframeRequested) => {
                            backend_ref.screen.request_keyframe();
                            backend_ref.webcam.request_keyframe();
                        }
                        Ok(NetEvent::RelayViewerCountChanged {
                            viewer_count,
                            is_relay_tree_active,
                        }) => {
                            if let Ok(mut g) = backend_ref.relay_viewer_count.lock() {
                                *g = (viewer_count, is_relay_tree_active);
                            }
                            let _ = app_handle.emit(
                                "chudcord://voice-state",
                                backend_ref.voice_state_payload(),
                            );
                        }
                        Ok(NetEvent::SoundboardPlayed {
                            space_id,
                            channel_id,
                            user_id,
                            clip_id,
                            clip_name,
                            emoji,
                            blob_hash,
                            volume_pct,
                            is_entrance,
                        }) => {
                            if user_id != backend_ref.identity.user_id() {
                                let _ = app_handle.emit(
                                    "chudcord://soundboard-played",
                                    SoundboardPlayedPayload {
                                        space_id: space_id.0.clone(),
                                        channel_id: channel_id.0.clone(),
                                        user_id: user_id.to_hex(),
                                        clip_id: clip_id.clone(),
                                        clip_name,
                                        emoji,
                                        is_entrance,
                                    },
                                );
                                // Decode and play incoming soundboard/entrance clip into local output mixer!
                                let bf = Arc::clone(&backend_ref);
                                let net_c = net.clone();
                                tokio::spawn(async move {
                                    let pcm = if let Some(bh) = blob_hash {
                                        if !bf.blobs.exists(&bh) {
                                            let _ = net_c.fetch_media_blob(&space_id, &bh).await;
                                        }
                                        bf.blobs
                                            .get_bytes(&bh)
                                            .ok()
                                            .and_then(|b| decode_audio_to_stereo_48k(&b).ok())
                                            .map(|(p, _)| p)
                                    } else {
                                        Some(synthesize_entrance_pcm(&clip_id))
                                    };
                                    if let Some(samples) = pcm {
                                        bf.voice.inject_soundboard_pcm(
                                            &samples,
                                            (volume_pct as f32) / 100.0,
                                        );
                                    }
                                });
                            }
                        }
                        Ok(NetEvent::PeerError { context, error }) => {
                            let _ = app_handle.emit(
                                "chudcord://peer-error",
                                PeerErrorPayload { context, error },
                            );
                        }
                        Ok(_) => {}
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    }
                }
            });

            // Lightweight speaking + mic dB meter ticker (only emits while in voice or mic test!)
            let meter_backend = Arc::clone(&setup_backend);
            let meter_app = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let mut interval = tokio::time::interval(Duration::from_millis(75));
                let mut prev_speaking: Vec<String> = Vec::new();
                loop {
                    interval.tick().await;
                    let active = meter_backend.voice.is_running()
                        || meter_backend.voice.is_mic_test_enabled();
                    if !active {
                        if !prev_speaking.is_empty() {
                            prev_speaking.clear();
                            let _ = meter_app.emit(
                                "chudcord://speaking",
                                SpeakingEventPayload {
                                    speaking_user_ids: Vec::new(),
                                },
                            );
                        }
                        continue;
                    }
                    let mic_db = meter_backend.voice.current_mic_db();
                    let self_spk = meter_backend.voice.is_self_speaking();
                    let _ = meter_app.emit(
                        "chudcord://audio-level",
                        AudioLevelEventPayload {
                            mic_db,
                            speaking: self_spk,
                        },
                    );
                    let mut speaking: Vec<String> = meter_backend
                        .voice
                        .speaking_peers()
                        .into_iter()
                        .map(|u| u.to_hex())
                        .collect();
                    if self_spk {
                        speaking.push(meter_backend.identity.user_id().to_hex());
                    }
                    speaking.sort();
                    if speaking != prev_speaking {
                        prev_speaking = speaking.clone();
                        let _ = meter_app.emit(
                            "chudcord://speaking",
                            SpeakingEventPayload {
                                speaking_user_ids: speaking,
                            },
                        );
                    }
                }
            });
            Ok(())
        })
        .register_uri_scheme_protocol("chudblob", |ctx, request| {
            let state = ctx.app_handle().state::<Arc<AppBackend>>();
            let path = request.uri().path();
            let range_hdr = request
                .headers()
                .get("range")
                .and_then(|v| v.to_str().ok());
            match state.resolve_blob_http(path, range_hdr) {
                Ok((status, bytes, mime, content_range, _total)) => {
                    let mut builder = Response::builder()
                        .status(status)
                        .header("Content-Type", mime)
                        .header("Accept-Ranges", "bytes")
                        .header("Cache-Control", "public, max-age=31536000, immutable");
                    if let Some(cr) = content_range {
                        builder = builder.header("Content-Range", cr);
                    }
                    builder
                        .body(bytes)
                        .unwrap_or_else(|_| Response::builder().status(500).body(Vec::new()).unwrap())
                }
                Err(_) => Response::builder()
                    .status(404)
                    .header("Content-Type", "text/plain")
                    .body(b"blob not found".to_vec())
                    .unwrap(),
            }
        })
        .register_uri_scheme_protocol("chudmedia", |ctx, request| {
            let state = ctx.app_handle().state::<Arc<AppBackend>>();
            let path = request.uri().path().trim_matches('/');
            if let Some(key) = path.strip_prefix("thumb/") {
                let decoded = url_decode_simple(key);
                if let Ok(cache) = state.thumbnail_cache.lock() {
                    if let Some(jpg) = cache.get(&decoded) {
                        return Response::builder()
                            .status(200)
                            .header("Content-Type", "image/jpeg")
                            .header("Cache-Control", "no-store")
                            .body(jpg.clone())
                            .unwrap();
                    }
                }
            }
            Response::builder()
                .status(404)
                .header("Content-Type", "text/plain")
                .body(b"media not found".to_vec())
                .unwrap()
        })
        .invoke_handler(tauri::generate_handler![
            get_bootstrap_state,
            get_space_snapshot,
            list_channel_messages,
            send_message_local,
            edit_message,
            delete_message,
            toggle_pin_message,
            toggle_reaction_local,
            send_typing,
            create_poll,
            vote_poll,
            create_space_local,
            update_space,
            leave_space,
            generate_invite_ticket,
            join_space_by_ticket,
            create_channel_local,
            update_channel,
            delete_channel,
            create_thread,
            upsert_guild_role,
            delete_guild_role,
            set_member_guild_roles,
            kick_member,
            generate_friend_ticket,
            add_friend_by_ticket,
            start_dm_with_user,
            create_group_dm,
            update_profile_local,
            update_space_member_profile,
            update_config_local,
            sync_now,
            list_audio_devices,
            pick_files_for_upload,
            ingest_file_paths,
            save_remix_image,
            save_blob_as,
            open_blob_in_system,
            check_blobs_local,
            start_blob_download,
            pause_blob_download,
            cancel_blob_download,
            upsert_custom_emoji,
            delete_custom_emoji,
            upsert_custom_sticker,
            delete_custom_sticker,
            join_voice_channel,
            leave_voice_channel,
            set_voice_mute,
            set_voice_deafen,
            set_ptt_pressed,
            set_rnnoise,
            set_peer_volume,
            set_peer_muted,
            set_mic_test,
            get_voice_state,
            list_capture_sources,
            start_screen_share,
            stop_screen_share,
            watch_stream,
            list_cameras,
            start_camera,
            stop_camera,
            set_video_background,
            subscribe_video_stream,
            upsert_soundboard_clip,
            delete_soundboard_clip,
            play_soundboard_clip,
            save_clip,
        ])
        .run(tauri::generate_context!())
        .expect("error while running ChudCord desktop application");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::Duration;

    #[tokio::test]
    async fn desktop_ipc_loads_real_identity_and_sqlite_spaces() {
        let root = std::env::temp_dir().join(format!(
            "chudcord-desktop-phase2-{}",
            uuid::Uuid::new_v4()
        ));
        let paths = AppPaths::from_root(root.clone()).expect("paths");
        let backend = AppBackend::open(paths.clone()).expect("open backend");
        let boot = backend.bootstrap_state().expect("bootstrap");

        assert!(!boot.user_id.is_empty());
        assert!(!boot.device_id.is_empty());
        assert_eq!(boot.spaces.len(), 1);
        assert_eq!(boot.spaces[0].name, "ChudCord HQ");

        let user_id_before = boot.user_id.clone();

        // Create a real guild + send a 4,200-char signed message + super reaction
        let new_space = backend
            .create_space("Rust Lab", "Zero servers", None)
            .await
            .expect("create space");
        let snap0 = backend.space_snapshot(&new_space.id).expect("snapshot");
        let text_ch = snap0
            .channels
            .iter()
            .find(|c| c.kind == ChannelKind::Text)
            .expect("text channel");
        let long_body = "a".repeat(4_200);
        let sent = backend
            .send_message(&new_space.id.0, &text_ch.id.0, long_body.clone(), None, None)
            .await
            .expect("send long msg");
        backend
            .toggle_reaction(&new_space.id.0, &sent.id.0, "⚡", true)
            .await
            .expect("super react");

        let snap1 = backend.space_snapshot(&new_space.id).expect("snapshot 2");
        let msgs = snap1.messages.get(&text_ch.id.0).expect("msgs");
        assert_eq!(msgs.len(), 1);
        assert_eq!(msgs[0].content.len(), 4_200);
        assert_eq!(msgs[0].super_reactions.get("⚡").map(Vec::len), Some(1));

        // Verify chudblob:// GIF MIME sniffing
        let fake_gif = b"GIF89a\x01\x00\x01\x00\x00\x00\x00;";
        let gif_hash = backend.blobs.put_bytes(fake_gif).expect("put gif");
        let (bytes, mime) = backend
            .resolve_blob_response(&format!("/{}", gif_hash.0))
            .expect("resolve gif");
        assert_eq!(mime, "image/gif");
        assert_eq!(bytes, fake_gif);

        // Reopen backend and prove Ed25519 identity & SQLite data persisted
        drop(backend);
        let reopened = AppBackend::open(paths).expect("reopen");
        let boot2 = reopened.bootstrap_state().expect("bootstrap 2");
        assert_eq!(boot2.user_id, user_id_before);
        assert_eq!(boot2.spaces.len(), 2);

        let _ = fs::remove_dir_all(&root);
    }

    async fn wait_until<F>(label: &str, timeout: Duration, mut pred: F)
    where
        F: FnMut() -> bool,
    {
        let start = std::time::Instant::now();
        while !pred() {
            if start.elapsed() > timeout {
                panic!("timed out waiting for P2P convergence: {label}");
            }
            tokio::time::sleep(Duration::from_millis(60)).await;
        }
    }

    #[tokio::test]
    async fn two_backend_nodes_p2p_guild_roles_messaging_polls_group_dm_and_reconnect_catchup() {
        let root_a = std::env::temp_dir().join(format!(
            "chudcord-phase3-a-{}",
            uuid::Uuid::new_v4()
        ));
        let root_b = std::env::temp_dir().join(format!(
            "chudcord-phase3-b-{}",
            uuid::Uuid::new_v4()
        ));
        let paths_a = AppPaths::from_root(root_a.clone()).expect("paths a");
        let paths_b = AppPaths::from_root(root_b.clone()).expect("paths b");

        let backend_a = AppBackend::open(paths_a).expect("open a");
        let backend_b = AppBackend::open(paths_b.clone()).expect("open b");
        backend_a.start_net(RelayMode::Disabled).await.expect("net a");
        backend_b.start_net(RelayMode::Disabled).await.expect("net b");

        let uid_a = backend_a.identity.user_id();
        let uid_b = backend_b.identity.user_id();

        // 1. Node A updates full profile metadata + creates guild, category, forum, 384k voice, role & invite ticket
        let mut prof_a = backend_a.local_profile.lock().unwrap().clone();
        prof_a.display_name = "AliceP2P".into();
        prof_a.display_name_style = Some("aurora-grad".into());
        prof_a.avatar_decoration = Some("aurora-ring".into());
        prof_a.profile_frame = Some("midnight-glow".into());
        prof_a.typing_style = Some("wave".into());
        prof_a.custom_typing_text = Some("Shipping Rust…".into());
        backend_a.update_profile(prof_a).await.expect("profile a");

        let guild = backend_a
            .create_space("Serverless Guild", "Zero central server", Some("rust-p2p".into()))
            .await
            .expect("create guild");
        let cat = backend_a
            .create_channel(&guild.id.0, "Community", "Category", None, None, None)
            .await
            .expect("category");
        let forum = backend_a
            .create_channel(
                &guild.id.0,
                "ideas",
                "Forum",
                Some("Discuss ideas".into()),
                Some(cat.id.0.clone()),
                None,
            )
            .await
            .expect("forum");
        let voice = backend_a
            .create_channel(
                &guild.id.0,
                "studio-384k",
                "Voice",
                Some("High bitrate room".into()),
                Some(cat.id.0.clone()),
                Some(384),
            )
            .await
            .expect("voice");
        assert_eq!(voice.bitrate_kbps, 384);

        let core_role = backend_a
            .upsert_guild_role(
                &guild.id.0,
                None,
                "Core Devs".into(),
                0x00FF88,
                true,
                50,
                permissions::MANAGE_MESSAGES,
                true,
            )
            .await
            .expect("create role");

        let ticket = backend_a
            .generate_invite_ticket(&guild.id.0, Some("rust-p2p".into()))
            .await
            .expect("invite ticket");

        // 2. Node B redeems invite ticket over P2P and syncs full guild state
        let joined = backend_b
            .join_space_by_ticket(&ticket)
            .await
            .expect("node b join");
        assert_eq!(joined.id, guild.id);
        assert_eq!(joined.name, "Serverless Guild");
        assert_eq!(joined.vanity_slug.as_deref(), Some("rust-p2p"));

        let snap_b = backend_b.space_snapshot(&guild.id).expect("snap b");
        assert!(snap_b.channels.iter().any(|c| c.id == forum.id && c.kind == ChannelKind::Forum));
        assert!(snap_b.channels.iter().any(|c| c.id == voice.id && c.bitrate_kbps == 384));
        assert!(snap_b.roles.iter().any(|r| r.name == "Core Devs" && r.color_rgb == 0x00FF88));

        let synced_prof_a = backend_b.db.list_profiles().unwrap().get(&uid_a).cloned().expect("alice profile");
        assert_eq!(synced_prof_a.display_name_style.as_deref(), Some("aurora-grad"));
        assert_eq!(synced_prof_a.avatar_decoration.as_deref(), Some("aurora-ring"));
        assert_eq!(synced_prof_a.profile_frame.as_deref(), Some("midnight-glow"));
        assert_eq!(synced_prof_a.typing_style.as_deref(), Some("wave"));
        assert_eq!(synced_prof_a.custom_typing_text.as_deref(), Some("Shipping Rust…"));

        // Verify permission enforcement before Node B is granted Core Devs
        assert!(backend_b
            .create_channel(&guild.id.0, "illegal", "Text", None, None, None)
            .await
            .is_err());
        assert!(backend_b
            .upsert_guild_role(&guild.id.0, None, "Evil".into(), 0xFF0000, false, 1, 0, false)
            .await
            .is_err());

        // Wait until Node A learns Node B joined
        wait_until("node A learns node B joined", Duration::from_secs(5), || {
            backend_a.db.get_member(&guild.id, uid_b).ok().flatten().is_some()
        })
        .await;

        // Node A grants Node B the Core Devs role (MANAGE_MESSAGES)
        backend_a
            .set_member_guild_roles(&guild.id.0, &uid_b.to_hex(), vec![core_role.id.0.clone()])
            .await
            .expect("grant role");
        wait_until("node B receives Core Devs role", Duration::from_secs(5), || {
            backend_b
                .effective_permissions(&guild.id, uid_b)
                .map(|m| permissions::has_permission(m, permissions::MANAGE_MESSAGES))
                .unwrap_or(false)
        })
        .await;

        // 3. Exchange live 4,500-char Markdown msg, reply, edit, pin, normal + super reactions, per-server profile & poll
        let general = snap_b
            .channels
            .iter()
            .find(|c| c.name == "general")
            .expect("general channel");
        let long_msg = format!("**Hello P2P!** {}", "x".repeat(4_500));
        let msg_a = backend_a
            .send_message(&guild.id.0, &general.id.0, long_msg.clone(), None, None)
            .await
            .expect("long msg");
        wait_until("node B receives 4500-char msg", Duration::from_secs(5), || {
            backend_b.db.get_message(&msg_a.id).ok().flatten().is_some()
        })
        .await;

        // Node B edits its reply, pins Node A's message, reacts normally & super-reacts
        backend_b
            .toggle_pin_message(&guild.id.0, &msg_a.id.0, true)
            .await
            .expect("node b pin");
        let reply_b = backend_b
            .send_message(&guild.id.0, &general.id.0, "Original reply".into(), Some(msg_a.id.0.clone()), None)
            .await
            .expect("reply b");
        backend_b
            .edit_message(&guild.id.0, &reply_b.id.0, "Edited reply over Iroh".into())
            .await
            .expect("edit b");
        backend_b
            .toggle_reaction(&guild.id.0, &msg_a.id.0, "🔥", false)
            .await
            .expect("react");
        backend_b
            .toggle_reaction(&guild.id.0, &msg_a.id.0, "⚡", true)
            .await
            .expect("super react");
        backend_b
            .update_space_member_profile(
                &guild.id.0,
                SpaceMemberProfile {
                    nickname: Some("BobGuildNick".into()),
                    avatar_blob: None,
                    banner_blob: None,
                    bio: Some("Per-server bio".into()),
                    avatar_decoration: Some("cyber-halo".into()),
                    profile_frame: Some("neon-edge".into()),
                    updated_at_ms: Utc::now().timestamp_millis(),
                },
            )
            .await
            .expect("server profile");

        let poll = backend_a
            .create_poll(
                &guild.id.0,
                &general.id.0,
                "Best codec?".into(),
                vec![
                    PollOption { text: "Opus 384k".into(), emoji: Some("🎧".into()) },
                    PollOption { text: "FLAC".into(), emoji: Some("💿".into()) },
                ],
                false,
                Some(24),
            )
            .await
            .expect("poll");
        wait_until("node B receives poll", Duration::from_secs(5), || {
            backend_b
                .db
                .list_polls(&general.id)
                .map(|v| v.iter().any(|p| p.id == poll.id))
                .unwrap_or(false)
        })
        .await;
        backend_b
            .vote_poll(&guild.id.0, &poll.id.0, vec![0])
            .await
            .expect("vote");

        // Confirm convergence on Node A
        wait_until("node A converges pin/edit/vote/nick", Duration::from_secs(5), || {
            let pinned = backend_a.db.get_message(&msg_a.id).ok().flatten().is_some_and(|m| m.pinned && m.reactions.contains_key("🔥") && m.super_reactions.contains_key("⚡"));
            let edited = backend_a.db.get_message(&reply_b.id).ok().flatten().is_some_and(|m| m.content == "Edited reply over Iroh");
            let voted = backend_a.db.list_polls(&general.id).ok().is_some_and(|ps| ps.iter().any(|p| p.id == poll.id && p.votes.get(&0).is_some_and(|u| u.contains(&uid_b))));
            let nick = backend_a.db.get_member(&guild.id, uid_b).ok().flatten().is_some_and(|m| m.nickname.as_deref() == Some("BobGuildNick"));
            pinned && edited && voted && nick
        })
        .await;

        // 4. Encrypted Group DM creation & live sync
        let gdm = backend_a
            .create_group_dm("Squad HQ", vec![uid_b.to_hex()])
            .await
            .expect("create gdm");
        wait_until("node B receives Group DM invite", Duration::from_secs(5), || {
            backend_b.db.get_space(&gdm.id).ok().flatten().is_some_and(|s| s.is_group_dm && s.name == "Squad HQ")
        })
        .await;
        let gdm_ch = backend_a
            .db
            .list_channels(&gdm.id)
            .unwrap()
            .into_iter()
            .find(|c| c.kind == ChannelKind::Text)
            .expect("gdm text");
        let gdm_msg1 = backend_a
            .send_message(&gdm.id.0, &gdm_ch.id.0, "Group DM live check".into(), None, None)
            .await
            .expect("gdm msg1");
        wait_until("node B receives Group DM msg", Duration::from_secs(5), || {
            backend_b.db.get_message(&gdm_msg1.id).ok().flatten().is_some()
        })
        .await;

        // 5. Disconnect Node B, send offline messages from Node A, then reconnect Node B
        backend_b.shutdown_net().await;
        drop(backend_b);

        let off_1 = backend_a
            .send_message(&guild.id.0, &general.id.0, "Offline guild msg 1".into(), None, None)
            .await
            .expect("off 1");
        let off_2 = backend_a
            .send_message(&guild.id.0, &general.id.0, "Offline guild msg 2".into(), None, None)
            .await
            .expect("off 2");
        let off_gdm = backend_a
            .send_message(&gdm.id.0, &gdm_ch.id.0, "Offline group DM msg".into(), None, None)
            .await
            .expect("off gdm");

        let backend_b2 = AppBackend::open(paths_b).expect("reopen b");
        backend_b2.start_net(RelayMode::Disabled).await.expect("restart net b");

        // Automatic startup sync catches up all 3 offline messages with zero manual call!
        wait_until("node B catches up 3 offline msgs on reconnect", Duration::from_secs(8), || {
            backend_b2.db.get_message(&off_1.id).ok().flatten().is_some()
                && backend_b2.db.get_message(&off_2.id).ok().flatten().is_some()
                && backend_b2.db.get_message(&off_gdm.id).ok().flatten().is_some()
        })
        .await;

        backend_b2.shutdown_net().await;
        backend_a.shutdown_net().await;
        let _ = fs::remove_dir_all(&root_a);
        let _ = fs::remove_dir_all(&root_b);
    }

    #[tokio::test]
    async fn two_backend_nodes_p2p_chunked_blob_resume_tamper_rejection_and_expressions() {
        use chudcord_core::model::{BlobTransferRecord, BlobTransferState};
        use chudcord_storage::blobs::{chunk_count, DEFAULT_CHUNK_SIZE};

        let root_a = std::env::temp_dir().join(format!(
            "chudcord-phase4-a-{}",
            uuid::Uuid::new_v4()
        ));
        let root_b = std::env::temp_dir().join(format!(
            "chudcord-phase4-b-{}",
            uuid::Uuid::new_v4()
        ));
        let src_dir = std::env::temp_dir().join(format!(
            "chudcord-phase4-src-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&src_dir).expect("src dir");

        let backend_a = AppBackend::open(AppPaths::from_root(root_a.clone()).unwrap()).unwrap();
        let backend_b = AppBackend::open(AppPaths::from_root(root_b.clone()).unwrap()).unwrap();
        let _net_a = backend_a.start_net(RelayMode::Disabled).await.unwrap();
        let net_b = backend_b.start_net(RelayMode::Disabled).await.unwrap();

        // 1. Create guild on A & join on B
        let guild = backend_a
            .create_space("Media Guild", "Resumable 1GB+ transfers", Some("media-hub".into()))
            .await
            .unwrap();
        let ticket = backend_a
            .generate_invite_ticket(&guild.id.0, None)
            .await
            .unwrap();
        backend_b.join_space_by_ticket(&ticket).await.unwrap();

        let snap_a = backend_a.space_snapshot(&guild.id).unwrap();
        let general = snap_a
            .channels
            .iter()
            .find(|c| c.name == "general")
            .expect("general");

        // 2. Streaming upload of a 2.5 MiB file & P2P chunked download with live progress events
        let big_bytes: Vec<u8> = (0..(2_560 * 1024))
            .map(|i| ((i * 31 + 17) & 0xFF) as u8)
            .collect();
        let big_path = src_dir.join("capture-2p5mb.bin");
        fs::write(&big_path, &big_bytes).unwrap();
        let staged = backend_a.ingest_file_path(&big_path).unwrap();
        assert_eq!(staged.size_bytes, big_bytes.len() as u64);

        let att = AttachmentRef {
            hash: BlobHash(staged.hash.clone()),
            filename: staged.filename.clone(),
            mime: staged.mime.clone(),
            size_bytes: staged.size_bytes,
        };
        let msg = backend_a
            .send_message(
                &guild.id.0,
                &general.id.0,
                "Check out this capture".into(),
                None,
                Some(vec![att.clone()]),
            )
            .await
            .unwrap();
        wait_until("node B receives message with attachment", Duration::from_secs(5), || {
            backend_b.db.get_message(&msg.id).ok().flatten().is_some()
        })
        .await;

        let mut rx_b = net_b.subscribe();
        let ok = net_b
            .download_blob_resumable(
                &guild.id,
                &att.hash,
                att.filename.clone(),
                Some(att.size_bytes),
            )
            .await
            .unwrap();
        assert!(ok, "chunked download should succeed");

        let mut progress_count = 0usize;
        let mut saw_completed = false;
        while let Ok(ev) = rx_b.try_recv() {
            if let NetEvent::BlobProgress(bp) = ev {
                if bp.hash == att.hash {
                    progress_count += 1;
                    if bp.state == BlobTransferState::Completed {
                        saw_completed = true;
                    }
                }
            }
        }
        assert!(progress_count >= 3, "expected multiple BlobProgress events, got {progress_count}");
        assert!(saw_completed, "expected Completed BlobProgress event");
        assert_eq!(backend_b.blobs.get_bytes(&att.hash).unwrap(), big_bytes);

        // 3. Interrupt mid-flight & resume cleanly from `.part` (pre-populate first 5 of 12 chunks)
        let resume_bytes: Vec<u8> = (0..(3 * 1024 * 1024))
            .map(|i| ((i * 13 + 7) & 0xFF) as u8)
            .collect();
        let resume_path = src_dir.join("resume-3mb.bin");
        fs::write(&resume_path, &resume_bytes).unwrap();
        let staged_res = backend_a.ingest_file_path(&resume_path).unwrap();
        let res_hash = BlobHash(staged_res.hash.clone());
        let total_chunks = chunk_count(resume_bytes.len() as u64, DEFAULT_CHUNK_SIZE);
        assert_eq!(total_chunks, 12);

        let mut bm = vec![0u8; (total_chunks as usize).div_ceil(8)];
        for idx in 0..5u32 {
            let chunk = backend_a
                .blobs
                .read_chunk(&res_hash, idx, DEFAULT_CHUNK_SIZE)
                .unwrap();
            backend_b
                .blobs
                .write_partial_chunk(&res_hash, idx, DEFAULT_CHUNK_SIZE, &chunk)
                .unwrap();
            bm[(idx / 8) as usize] |= 1 << (idx % 8);
        }
        backend_b
            .db
            .upsert_blob_transfer(
                &BlobTransferRecord {
                    blob_hash: res_hash.clone(),
                    space_id: Some(guild.id.clone()),
                    filename: "resume-3mb.bin".into(),
                    total_bytes: resume_bytes.len() as u64,
                    chunk_size: DEFAULT_CHUNK_SIZE as u32,
                    total_chunks,
                    completed_chunks: 5,
                    state: BlobTransferState::Paused,
                    updated_at_ms: Utc::now().timestamp_millis(),
                },
                &bm,
            )
            .unwrap();

        let resumed = net_b
            .download_blob_resumable(
                &guild.id,
                &res_hash,
                "resume-3mb.bin".into(),
                Some(resume_bytes.len() as u64),
            )
            .await
            .unwrap();
        assert!(resumed, "resumed download should complete");
        assert_eq!(backend_b.blobs.get_bytes(&res_hash).unwrap(), resume_bytes);
        assert!(!backend_b.blobs.partial_path(&res_hash).exists());

        // Tamper rejection: corrupted chunk in `.part` fails BLAKE3 finalize and cleans up `.part`
        let expected_tamper = b"authentic payload bytes for tamper test";
        let tamper_hash = BlobHash::from_bytes(expected_tamper);
        let mut corrupted = expected_tamper.to_vec();
        corrupted[5] ^= 0xFF;
        backend_b
            .blobs
            .write_partial_chunk(&tamper_hash, 0, DEFAULT_CHUNK_SIZE, &corrupted)
            .unwrap();
        assert!(backend_b
            .blobs
            .finalize_partial(&tamper_hash, expected_tamper.len() as u64)
            .is_err());
        assert!(!backend_b.blobs.partial_path(&tamper_hash).exists());
        assert!(!backend_b.blobs.exists(&tamper_hash));

        // 4. Sync animated emoji, sticker, animated GIF avatar, animated WebP banner & PNG splash
        let gif_avatar = b"GIF89a\x01\x00\x01\x00\x80\x00\x00\xff\x00\x00\x00\x00\x00,\x00\x00\x00\x00\x01\x00\x01\x00\x00\x02\x02D\x01\x00;";
        let mut webp_banner = Vec::from(&b"RIFF\x20\x00\x00\x00WEBPVP8X\x0a\x00\x00\x00\x02\x00\x00\x00\x00\x00\x00\x00\x00\x00ANIM\x06\x00\x00\x00\x00\x00\x00\x00\x00\x00"[..]);
        webp_banner.extend_from_slice(&[0u8; 64]);
        let gif_emoji = b"GIF89a\x02\x00\x02\x00\x00\x00\x00;";
        let png_sticker = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x06\x00\x00\x00\x1f\x15\xc4\x89";
        let png_splash = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR\x00\x00\x00\x02\x00\x00\x00\x02\x08\x06\x00\x00\x00r\xb6\r$";

        let av_hash = backend_a.blobs.put_bytes(gif_avatar).unwrap();
        let bn_hash = backend_a.blobs.put_bytes(&webp_banner).unwrap();
        let em_hash = backend_a.blobs.put_bytes(gif_emoji).unwrap();
        let st_hash = backend_a.blobs.put_bytes(png_sticker).unwrap();
        let sp_hash = backend_a.blobs.put_bytes(png_splash).unwrap();

        let mut prof_a = backend_a.local_profile.lock().unwrap().clone();
        prof_a.avatar_blob = Some(av_hash.clone());
        prof_a.avatar_mime = Some("image/gif".into());
        prof_a.banner_blob = Some(bn_hash.clone());
        backend_a.update_profile(prof_a).await.unwrap();

        backend_a
            .update_space(
                &guild.id.0,
                "Media Guild".into(),
                "Resumable 1GB+ transfers".into(),
                Some("media-hub".into()),
                Some(em_hash.0.clone()),
                Some(bn_hash.0.clone()),
                Some(sp_hash.0.clone()),
            )
            .await
            .unwrap();

        let saved_em = backend_a
            .upsert_custom_emoji(
                &guild.id.0,
                None,
                "PartyBlob".into(),
                em_hash.0.clone(),
                "image/gif".into(),
                true,
            )
            .await
            .unwrap();
        assert_eq!(saved_em.name, "partyblob");
        assert!(saved_em.animated);

        backend_a
            .upsert_custom_sticker(
                &guild.id.0,
                None,
                "Rust Ferris".into(),
                "Happy crab".into(),
                "rust,crab".into(),
                st_hash.0.clone(),
                "image/png".into(),
                false,
            )
            .await
            .unwrap();

        wait_until("node B receives emoji, sticker, and splash metadata", Duration::from_secs(6), || {
            let boot_b = backend_b.bootstrap_state().unwrap();
            let has_em = boot_b.custom_emojis.iter().any(|e| e.name == "partyblob" && e.animated);
            let has_st = boot_b.custom_stickers.iter().any(|s| s.name == "Rust Ferris");
            let has_sp = backend_b
                .db
                .get_space(&guild.id)
                .ok()
                .flatten()
                .and_then(|s| s.splash_blob)
                .is_some();
            has_em && has_st && has_sp
        })
        .await;

        backend_b.auto_fetch_space_media(&guild.id).await;
        assert!(backend_b.blobs.exists(&av_hash));
        assert!(backend_b.blobs.exists(&bn_hash));
        assert!(backend_b.blobs.exists(&em_hash));
        assert!(backend_b.blobs.exists(&st_hash));
        assert!(backend_b.blobs.exists(&sp_hash));

        // Verify MIME detection & HTTP 206 Range serving for chudblob://
        assert_eq!(backend_b.resolve_blob_response(&format!("/{}", av_hash.0)).unwrap().1, "image/gif");
        assert_eq!(backend_b.resolve_blob_response(&format!("/{}", bn_hash.0)).unwrap().1, "image/webp");
        assert_eq!(backend_b.resolve_blob_response(&format!("/{}", st_hash.0)).unwrap().1, "image/png");
        let (status, slice, mime, cr, total) = backend_b
            .resolve_blob_http(&format!("/{}?v=2", att.hash.0), Some("bytes=0-63"))
            .unwrap();
        assert_eq!(status, 206);
        assert_eq!(slice.len(), 64);
        assert_eq!(&slice[..], &big_bytes[..64]);
        assert_eq!(mime, "application/octet-stream");
        assert_eq!(total, big_bytes.len() as u64);
        assert_eq!(cr.as_deref(), Some(format!("bytes 0-63/{}", big_bytes.len()).as_str()));

        backend_b.shutdown_net().await;
        backend_a.shutdown_net().await;
        let _ = fs::remove_dir_all(&root_a);
        let _ = fs::remove_dir_all(&root_b);
        let _ = fs::remove_dir_all(&src_dir);
    }

    #[tokio::test]
    async fn two_backend_nodes_p2p_384kbps_voice_4k60_video_soundboard_and_clips() {
        use chudcord_media::{
            encode_opus_stereo_frame, encode_pcm_wav, screen::TileDeltaEncoder,
            voice_sample_rate, VoicePacket,
        };

        let root_a = std::env::temp_dir().join(format!("chudcord-phase5-a-{}", uuid::Uuid::new_v4()));
        let root_b = std::env::temp_dir().join(format!("chudcord-phase5-b-{}", uuid::Uuid::new_v4()));
        let backend_a = Arc::new(AppBackend::open(AppPaths::from_root(root_a.clone()).unwrap()).unwrap());
        let backend_b = Arc::new(AppBackend::open(AppPaths::from_root(root_b.clone()).unwrap()).unwrap());
        let net_a = backend_a.start_net(RelayMode::Disabled).await.unwrap();
        let net_b = backend_b.start_net(RelayMode::Disabled).await.unwrap();

        // 1. Create guild with 384 kbps voice channel & join from Node B
        let guild = backend_a
            .create_space("Voice Studio", "384k + 4K60", Some("studio".into()))
            .await
            .unwrap();
        let voice_ch = backend_a
            .create_channel(&guild.id.0, "Studio 384k", "Voice", None, None, Some(384))
            .await
            .unwrap();
        assert_eq!(voice_ch.bitrate_kbps, 384);
        let ticket = backend_a.generate_invite_ticket(&guild.id.0, None).await.unwrap();
        backend_b.join_space_by_ticket(&ticket).await.unwrap();

        let mut rx_b = net_b.subscribe();
        let bob_hint = net_b.local_peer_hint();
        let alice_hint = net_a.local_peer_hint();

        // 2. Exchange 384 kbps stereo Opus packet over QUIC datagram + verify speaking detection
        let mut stereo = Vec::with_capacity(960 * 2);
        for i in 0..960 {
            let s = (2.0 * std::f32::consts::PI * 440.0 * i as f32 / voice_sample_rate() as f32).sin() * 0.5;
            stereo.push(s);
            stereo.push(s);
        }
        let opus_384 = encode_opus_stereo_frame(&stereo, 384).expect("384k opus encode");
        let vpkt = VoicePacket {
            space_id: guild.id.0.clone(),
            channel_id: voice_ch.id.0.clone(),
            sender: backend_a.identity.user_id(),
            sequence: 1,
            timestamp_ms: 20,
            opus_payload: opus_384,
        };
        net_a.send_voice_packet(&guild.id, &[bob_hint.clone()], &vpkt).await;

        let got_voice = tokio::time::timeout(Duration::from_secs(4), async {
            loop {
                if let Ok(NetEvent::VoicePacketReceived(p)) = rx_b.recv().await {
                    return p;
                }
            }
        })
        .await
        .expect("bob receives 384k stereo opus packet");
        assert_eq!(got_voice.sender, backend_a.identity.user_id());
        // Direct NetNode -> VoiceEngine sink should register Alice as speaking!
        assert!(backend_b.voice.speaking_peers().contains(&backend_a.identity.user_id()));

        // 3. Upload & sync Soundboard clip + broadcast Entrance Sound trigger
        let chime_pcm = synthesize_entrance_pcm("fanfare");
        let wav_bytes = encode_pcm_wav(
            &chime_pcm.iter().map(|&s| (s * 32767.0) as i16).collect::<Vec<_>>(),
            voice_sample_rate(),
            2,
        );
        let clip_blob = backend_a.blobs.put_bytes(&wav_bytes).unwrap();
        let sb_clip = backend_a
            .upsert_soundboard_clip(
                &guild.id.0,
                None,
                "Airhorn Test".into(),
                "📯".into(),
                clip_blob.0.clone(),
                "audio/wav".into(),
                450,
                110,
            )
            .await
            .unwrap();
        wait_until("node B receives soundboard clip metadata", Duration::from_secs(5), || {
            backend_b
                .db
                .list_all_soundboard_clips()
                .ok()
                .is_some_and(|list| list.iter().any(|c| c.id == sb_clip.id && c.name == "Airhorn Test"))
        })
        .await;
        backend_b.auto_fetch_space_media(&guild.id).await;
        assert!(backend_b.blobs.exists(&clip_blob), "soundboard blob auto-fetched");

        net_a
            .broadcast_soundboard_played(
                guild.id.clone(),
                voice_ch.id.clone(),
                sb_clip.id.0.clone(),
                sb_clip.name.clone(),
                sb_clip.emoji.clone(),
                Some(clip_blob.clone()),
                110,
                true,
            )
            .await;
        let got_sb = tokio::time::timeout(Duration::from_secs(4), async {
            loop {
                if let Ok(NetEvent::SoundboardPlayed { clip_name, is_entrance, .. }) = rx_b.recv().await {
                    return (clip_name, is_entrance);
                }
            }
        })
        .await
        .expect("bob receives soundboard/entrance event");
        assert_eq!(got_sb.0, "Airhorn Test");
        assert!(got_sb.1);

        // 4. Stream Tile-Delta keyframe + delta frames over ordered QUIC (verified via VideoPacketReady & DecodedVideoFrameReady)
        net_b
            .set_watch_stream(
                guild.id.clone(),
                voice_ch.id.clone(),
                backend_a.identity.user_id(),
                alice_hint,
                true,
            )
            .await;
        tokio::time::sleep(Duration::from_millis(120)).await;

        let w = 640u32;
        let h = 368u32;
        let mut rgba = vec![32u8; (w * h * 4) as usize];
        let mut enc = TileDeltaEncoder::new(w, h, 60, 24_000);
        let (is_kf0, tiles0, idx0, _, _) = enc.encode_frame(&rgba, true).unwrap();
        let kf_pkt = VideoPacket {
            space_id: guild.id.0.clone(),
            channel_id: voice_ch.id.0.clone(),
            broadcaster: backend_a.identity.user_id(),
            width: w,
            height: h,
            fps: 60,
            frame_index: idx0,
            is_keyframe: is_kf0,
            tiles: tiles0,
            is_webcam: false,
        };
        net_a.broadcast_video_packet(&guild.id, &kf_pkt).await;

        for y in 40..80 {
            for x in 40..80 {
                let p = (y * w as usize + x) * 4;
                rgba[p] = 250;
                rgba[p + 1] = 120;
                rgba[p + 2] = 60;
            }
        }
        let (is_kf1, tiles1, idx1, _, _) = enc.encode_frame(&rgba, false).unwrap();
        assert!(!is_kf1);
        let delta_pkt = VideoPacket {
            space_id: guild.id.0.clone(),
            channel_id: voice_ch.id.0.clone(),
            broadcaster: backend_a.identity.user_id(),
            width: w,
            height: h,
            fps: 60,
            frame_index: idx1,
            is_keyframe: false,
            tiles: tiles1,
            is_webcam: false,
        };
        net_a.broadcast_video_packet(&guild.id, &delta_pkt).await;

        let mut saw_kf = false;
        let mut saw_delta = false;
        tokio::time::timeout(Duration::from_secs(5), async {
            while !(saw_kf && saw_delta) {
                if let Ok(NetEvent::VideoPacketReady { packet, hop_count }) = rx_b.recv().await {
                    assert_eq!(hop_count, 1);
                    if packet.is_keyframe && packet.frame_index == 0 {
                        saw_kf = true;
                    } else if !packet.is_keyframe && packet.frame_index == 1 {
                        saw_delta = true;
                    }
                }
            }
        })
        .await
        .expect("bob receives ordered keyframe + delta packets");
        assert!(saw_kf && saw_delta);

        // 5. Capture a Clip from rolling buffer, persist in BlobStore, and verify RIFF AVI MIME via chudblob://
        backend_a.clips.push_video_rgba_at(&rgba, w, h, 2_000);
        backend_a.clips.push_video_rgba_at(&rgba, w, h, 2_100);
        backend_a.clips.push_audio_stereo_48k_at(&stereo, 2_000);
        let saved = backend_a.save_clip(None, None).expect("save clip");
        assert_eq!(saved.mime, "video/x-msvideo");
        assert!(saved.frame_count >= 2);
        assert!(saved.has_audio);
        let (status, clip_bytes, mime, _, _) = backend_a
            .resolve_blob_http(&format!("/{}", saved.hash), None)
            .expect("resolve clip blob");
        assert_eq!(status, 200);
        assert_eq!(mime, "video/x-msvideo");
        assert_eq!(&clip_bytes[0..4], b"RIFF");
        assert_eq!(&clip_bytes[8..12], b"AVI ");

        backend_b.shutdown_net().await;
        backend_a.shutdown_net().await;
        let _ = fs::remove_dir_all(&root_a);
        let _ = fs::remove_dir_all(&root_b);
    }
}