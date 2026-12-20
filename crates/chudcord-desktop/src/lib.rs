use std::collections::BTreeMap;
use std::sync::Mutex;

use anyhow::Result;
use chrono::Utc;
use chudcord_core::{
    config::AppConfig,
    crypto::SpaceKey,
    events::{EventPayload, Hlc, SyncEvent},
    identity::LocalIdentity,
    model::{
        permissions, BlobHash, BlobTransferRecord, Channel, ChannelId, ChannelKind, ChatMessage,
        CustomEmoji, CustomSticker, GuildRole, Member, MessageId, Poll, RoleId, ServerFolder,
        SoundboardClip, Space, SpaceId, UserProfile, MAX_MESSAGE_CHARS,
    },
};
use chudcord_media::{AudioDeviceInfo, VoiceEngine};
use chudcord_storage::{AppPaths, BlobStore, ConfigStore, Database, IdentityStore};
use serde::{Deserialize, Serialize};
use tauri::{http::Response, Manager, State};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootstrapState {
    pub user_id: String,
    pub device_id: String,
    pub profile: UserProfile,
    pub config: AppConfig,
    pub spaces: Vec<Space>,
    pub folders: Vec<ServerFolder>,
    pub profiles: BTreeMap<String, UserProfile>,
    pub custom_emojis: Vec<CustomEmoji>,
    pub custom_stickers: Vec<CustomSticker>,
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
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioDevicesList {
    pub inputs: Vec<AudioDeviceInfo>,
    pub outputs: Vec<AudioDeviceInfo>,
}

/// Real local-first Rust backend for the Tauri v2 desktop client (zero servers, zero mock arrays).
pub struct AppBackend {
    pub paths: AppPaths,
    pub identity: LocalIdentity,
    pub db: Database,
    pub blobs: BlobStore,
    pub config: Mutex<AppConfig>,
    pub local_profile: Mutex<UserProfile>,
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

        let backend = Self {
            paths,
            identity,
            db,
            blobs,
            config: Mutex::new(config),
            local_profile: Mutex::new(local_profile),
        };

        // Seed a real cryptographically signed welcome guild on a brand-new database.
        if backend.db.list_spaces()?.is_empty() {
            backend.seed_welcome_space()?;
        }

        Ok(backend)
    }

    fn seed_welcome_space(&self) -> Result<()> {
        let space_id = SpaceId::new();
        let general_id = ChannelId::new();
        let voice_id = ChannelId::new();
        let media_id = ChannelId::new();
        let stage_id = ChannelId::new();

        let key = SpaceKey::generate(1);
        self.db.save_space_key(&space_id, &key)?;

        let created = self.apply_signed(
            &space_id,
            EventPayload::SpaceCreated {
                name: "ChudCord HQ".into(),
                description: "Your serverless peer-to-peer Rust guild.".into(),
                is_dm: false,
                dm_peer_id: None,
                default_text_channel_id: general_id.clone(),
                default_voice_channel_id: Some(voice_id),
            },
        )?;
        let _ = created;

        self.apply_signed(
            &space_id,
            EventPayload::ChannelCreated {
                channel_id: media_id,
                name: "media-and-links".into(),
                topic: "500MB+ resumable BLAKE3 P2P file drops & animated embeds".into(),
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
                content: "Welcome to **ChudCord** — 100% serverless, local-first, and Ed25519-signed.\n\nCreate or join a guild with a `chudcord://invite/...` ticket, drop 500MB+ files via chunked BLAKE3 transfers, or hop into **Lounge** for up to **384 kbps Opus** voice."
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

    pub fn bootstrap_state(&self) -> Result<BootstrapState> {
        let profiles_map = self.db.list_profiles()?;
        let profiles = profiles_map
            .into_iter()
            .map(|(k, v)| (k.to_hex(), v))
            .collect();
        Ok(BootstrapState {
            user_id: self.identity.user_id().to_hex(),
            device_id: self.identity.certificate.device_id.to_hex(),
            profile: self.local_profile.lock().unwrap().clone(),
            config: self.config.lock().unwrap().clone(),
            spaces: self.db.list_spaces()?,
            folders: self.db.list_server_folders()?,
            profiles,
            custom_emojis: self.db.list_custom_emojis(None)?,
            custom_stickers: self.db.list_custom_stickers(None)?,
            active_transfers: self.db.list_active_blob_transfers()?,
        })
    }

    pub fn space_snapshot(&self, space_id: &SpaceId) -> Result<SpaceSnapshot> {
        let channels = self.db.list_channels(space_id)?;
        let members = self.db.list_members(space_id)?;
        let roles = self.db.list_guild_roles(space_id)?;
        let soundboard_clips = self.db.list_soundboard_clips(space_id)?;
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
        })
    }

    pub fn send_message(
        &self,
        space_id: &str,
        channel_id: &str,
        content: String,
        reply_to: Option<String>,
    ) -> Result<ChatMessage> {
        let trimmed = content.trim();
        if trimmed.is_empty() {
            anyhow::bail!("message cannot be empty");
        }
        if trimmed.chars().count() > MAX_MESSAGE_CHARS {
            anyhow::bail!("message exceeds {MAX_MESSAGE_CHARS} character limit");
        }
        let sp = SpaceId(space_id.to_string());
        let ch = ChannelId(channel_id.to_string());
        let msg_id = MessageId::new();
        let reply = reply_to.map(MessageId);
        let ev = self.apply_signed(
            &sp,
            EventPayload::MessagePosted {
                message_id: msg_id.clone(),
                channel_id: ch.clone(),
                content: trimmed.to_string(),
                reply_to: reply.clone(),
                attachments: Vec::new(),
            },
        )?;
        Ok(ChatMessage {
            id: msg_id,
            space_id: sp,
            channel_id: ch,
            author_id: self.identity.user_id(),
            content: trimmed.to_string(),
            reply_to: reply,
            attachments: Vec::new(),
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

    pub fn toggle_reaction(
        &self,
        space_id: &str,
        message_id: &str,
        emoji: &str,
        is_super: bool,
    ) -> Result<()> {
        let sp = SpaceId(space_id.to_string());
        let mid = MessageId(message_id.to_string());
        if is_super {
            self.apply_signed(
                &sp,
                EventPayload::SuperReactionAdded {
                    message_id: mid,
                    emoji: emoji.to_string(),
                },
            )?;
            return Ok(());
        }
        let me = self.identity.user_id();
        let channels = self.db.list_channels(&sp)?;
        let mut already_reacted = false;
        'outer: for ch in &channels {
            for msg in self.db.list_messages(&ch.id, 500)? {
                if msg.id == mid {
                    already_reacted = msg
                        .reactions
                        .get(emoji)
                        .is_some_and(|users| users.contains(&me));
                    break 'outer;
                }
            }
        }
        let payload = if already_reacted {
            EventPayload::ReactionRemoved {
                message_id: mid,
                emoji: emoji.to_string(),
            }
        } else {
            EventPayload::ReactionAdded {
                message_id: mid,
                emoji: emoji.to_string(),
            }
        };
        self.apply_signed(&sp, payload)?;
        Ok(())
    }

    pub fn create_space(&self, name: &str, description: &str) -> Result<Space> {
        let space_id = SpaceId::new();
        let general_id = ChannelId::new();
        let voice_id = ChannelId::new();
        let key = SpaceKey::generate(1);
        self.db.save_space_key(&space_id, &key)?;
        self.apply_signed(
            &space_id,
            EventPayload::SpaceCreated {
                name: name.trim().to_string(),
                description: description.trim().to_string(),
                is_dm: false,
                dm_peer_id: None,
                default_text_channel_id: general_id,
                default_voice_channel_id: Some(voice_id),
            },
        )?;
        self.db
            .list_spaces()?
            .into_iter()
            .find(|s| s.id == space_id)
            .ok_or_else(|| anyhow::anyhow!("created space missing from sqlite"))
    }

    pub fn create_channel(
        &self,
        space_id: &str,
        name: &str,
        kind: &str,
        category_id: Option<String>,
    ) -> Result<Channel> {
        let sp = SpaceId(space_id.to_string());
        let ch_id = ChannelId::new();
        let existing = self.db.list_channels(&sp)?;
        let position = existing.len() as i32;
        let ch_kind = ChannelKind::from_str_lossy(kind);
        self.apply_signed(
            &sp,
            EventPayload::ChannelCreated {
                channel_id: ch_id.clone(),
                name: name.trim().to_string(),
                topic: String::new(),
                kind: ch_kind,
                position,
            },
        )?;
        if category_id.is_some() {
            self.apply_signed(
                &sp,
                EventPayload::ChannelHierarchyUpdated {
                    channel_id: ch_id.clone(),
                    category_id: category_id.map(ChannelId),
                    position,
                    bitrate_kbps: if ch_kind == ChannelKind::Voice { 128 } else { 96 },
                },
            )?;
        }
        self.db
            .list_channels(&sp)?
            .into_iter()
            .find(|c| c.id == ch_id)
            .ok_or_else(|| anyhow::anyhow!("created channel missing from sqlite"))
    }

    pub fn update_profile(&self, mut profile: UserProfile) -> Result<UserProfile> {
        profile.user_id = self.identity.user_id();
        profile.updated_at_ms = Utc::now().timestamp_millis();
        self.db.upsert_profile_local(&profile)?;
        for sp in self.db.list_spaces()? {
            let _ = self.apply_signed(
                &sp.id,
                EventPayload::ProfileUpdated {
                    profile: profile.clone(),
                },
            );
        }
        *self.local_profile.lock().unwrap() = profile.clone();
        Ok(profile)
    }

    pub fn update_config(&self, config: AppConfig) -> Result<AppConfig> {
        ConfigStore::save(&self.paths.config_path(), &config)?;
        *self.config.lock().unwrap() = config.clone();
        Ok(config)
    }

    /// Resolve a `chudblob://localhost/<blake3_hex>` asset request with MIME sniffing
    /// so animated GIF/APNG/WebP avatars, banners, emojis, and attachments play natively.
    pub fn resolve_blob_response(&self, hash_hex: &str) -> Result<(Vec<u8>, &'static str), String> {
        let cleaned = hash_hex.trim_matches('/');
        if cleaned.is_empty() {
            return Err("empty blob hash".into());
        }
        let bytes = self
            .blobs
            .get_bytes(&BlobHash(cleaned.to_string()))
            .map_err(|e| e.to_string())?;
        let mime = sniff_mime(&bytes);
        Ok((bytes, mime))
    }
}

fn sniff_mime(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        "image/gif"
    } else if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        "image/png"
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "image/jpeg"
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "image/webp"
    } else if bytes.starts_with(b"OggS") {
        "audio/ogg"
    } else {
        "application/octet-stream"
    }
}

fn map_err<E: std::fmt::Display>(err: E) -> String {
    err.to_string()
}

#[tauri::command]
fn get_bootstrap_state(state: State<'_, AppBackend>) -> Result<BootstrapState, String> {
    state.bootstrap_state().map_err(map_err)
}

#[tauri::command]
fn get_space_snapshot(
    state: State<'_, AppBackend>,
    space_id: String,
) -> Result<SpaceSnapshot, String> {
    state.space_snapshot(&SpaceId(space_id)).map_err(map_err)
}

#[tauri::command]
fn list_channel_messages(
    state: State<'_, AppBackend>,
    channel_id: String,
    limit: usize,
) -> Result<Vec<ChatMessage>, String> {
    state
        .db
        .list_messages(&ChannelId(channel_id), limit.clamp(1, 1000))
        .map_err(map_err)
}

#[tauri::command]
fn send_message_local(
    state: State<'_, AppBackend>,
    space_id: String,
    channel_id: String,
    content: String,
    reply_to: Option<String>,
) -> Result<ChatMessage, String> {
    state
        .send_message(&space_id, &channel_id, content, reply_to)
        .map_err(map_err)
}

#[tauri::command]
fn toggle_reaction_local(
    state: State<'_, AppBackend>,
    space_id: String,
    message_id: String,
    emoji: String,
    is_super: bool,
) -> Result<(), String> {
    state
        .toggle_reaction(&space_id, &message_id, &emoji, is_super)
        .map_err(map_err)
}

#[tauri::command]
fn create_space_local(
    state: State<'_, AppBackend>,
    name: String,
    description: String,
) -> Result<Space, String> {
    state.create_space(&name, &description).map_err(map_err)
}

#[tauri::command]
fn create_channel_local(
    state: State<'_, AppBackend>,
    space_id: String,
    name: String,
    kind: String,
    category_id: Option<String>,
) -> Result<Channel, String> {
    state
        .create_channel(&space_id, &name, &kind, category_id)
        .map_err(map_err)
}

#[tauri::command]
fn update_profile_local(
    state: State<'_, AppBackend>,
    profile: UserProfile,
) -> Result<UserProfile, String> {
    state.update_profile(profile).map_err(map_err)
}

#[tauri::command]
fn update_config_local(
    state: State<'_, AppBackend>,
    config: AppConfig,
) -> Result<AppConfig, String> {
    state.update_config(config).map_err(map_err)
}

#[tauri::command]
fn list_audio_devices() -> AudioDevicesList {
    AudioDevicesList {
        inputs: VoiceEngine::list_input_devices_static(),
        outputs: VoiceEngine::list_output_devices_static(),
    }
}

pub fn run() {
    let _ = tracing_subscriber::fmt::try_init();
    let paths = AppPaths::default_system().expect("failed to resolve ChudCord data directory");
    let backend = AppBackend::open(paths).expect("failed to open ChudCord local backend");

    tauri::Builder::default()
        .manage(backend)
        .register_uri_scheme_protocol("chudblob", |ctx, request| {
            let state = ctx.app_handle().state::<AppBackend>();
            let path = request.uri().path();
            match state.resolve_blob_response(path) {
                Ok((bytes, mime)) => Response::builder()
                    .status(200)
                    .header("Content-Type", mime)
                    .header("Cache-Control", "public, max-age=31536000, immutable")
                    .body(bytes)
                    .unwrap_or_else(|_| Response::builder().status(500).body(Vec::new()).unwrap()),
                Err(_) => Response::builder()
                    .status(404)
                    .header("Content-Type", "text/plain")
                    .body(b"blob not found".to_vec())
                    .unwrap(),
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_bootstrap_state,
            get_space_snapshot,
            list_channel_messages,
            send_message_local,
            toggle_reaction_local,
            create_space_local,
            create_channel_local,
            update_profile_local,
            update_config_local,
            list_audio_devices,
        ])
        .run(tauri::generate_context!())
        .expect("error while running ChudCord desktop application");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn desktop_ipc_loads_real_identity_and_sqlite_spaces() {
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
            .create_space("Rust Lab", "Zero servers")
            .expect("create space");
        let snap0 = backend.space_snapshot(&new_space.id).expect("snapshot");
        let text_ch = snap0
            .channels
            .iter()
            .find(|c| c.kind == ChannelKind::Text)
            .expect("text channel");
        let long_body = "a".repeat(4_200);
        let sent = backend
            .send_message(&new_space.id.0, &text_ch.id.0, long_body.clone(), None)
            .expect("send long msg");
        backend
            .toggle_reaction(&new_space.id.0, &sent.id.0, "⚡", true)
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
}
