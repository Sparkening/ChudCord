use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, RwLock};

use anyhow::Result;
use chrono::Utc;
use chudcord_core::{
    config::AppConfig,
    crypto::{derive_dm_key, seal_space_key_for_member, SpaceKey},
    events::{EventPayload, Hlc, SyncEvent},
    identity::{LocalIdentity, UserId},
    model::{
        permissions, BlobHash, BlobTransferRecord, Channel, ChannelId, ChannelKind, ChatMessage,
        CustomEmoji, CustomSticker, FriendTicket, GuildRole, InviteTicket, Member, MessageId,
        PeerHint, Poll, PollId, PollOption, PresenceStatus, Role, RoleId, ServerFolder,
        SoundboardClip, Space, SpaceId, SpaceMemberProfile, UserProfile, MAX_MESSAGE_CHARS,
    },
};
use chudcord_media::{AudioDeviceInfo, VoiceEngine};
use chudcord_net::{NetEvent, NetNode};
use chudcord_storage::{AppPaths, BlobStore, ConfigStore, Database, IdentityStore};
use iroh::RelayMode;
use serde::{Deserialize, Serialize};
use tauri::{http::Response, Emitter, Manager, State};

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
            net: RwLock::new(None),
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

    pub async fn update_space(
        &self,
        space_id: &str,
        name: String,
        description: String,
        vanity_slug: Option<String>,
        icon_blob: Option<String>,
        banner_blob: Option<String>,
    ) -> Result<Space> {
        let sp = SpaceId(space_id.to_string());
        self.require_permission(&sp, permissions::MANAGE_GUILD, "Manage Server")?;
        let current = self
            .db
            .get_space(&sp)?
            .ok_or_else(|| anyhow::anyhow!("space not found"))?;
        self.apply_and_broadcast(
            &sp,
            EventPayload::SpaceUpdated {
                name: name.trim().to_string(),
                description: description.trim().to_string(),
                icon_blob: icon_blob.map(BlobHash).or(current.icon_blob),
            },
        )
        .await?;
        let clean_slug = vanity_slug
            .map(|s| s.trim().to_lowercase().replace(' ', "-"))
            .filter(|s| !s.is_empty());
        self.apply_and_broadcast(
            &sp,
            EventPayload::SpaceBrandingUpdated {
                banner_blob: banner_blob.map(BlobHash).or(current.banner_blob),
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
    ) -> Result<ChatMessage> {
        let trimmed = content.trim();
        if trimmed.is_empty() {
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
                    attachments: Vec::new(),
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
        *self.config.lock().unwrap() = config.clone();
        Ok(config)
    }

    /// Resolve a `chudblob://localhost/<blake3_hex>` asset request with MIME sniffing.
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
) -> Result<ChatMessage, String> {
    state
        .send_message(&space_id, &channel_id, content, reply_to)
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
async fn update_space(
    state: State<'_, Arc<AppBackend>>,
    space_id: String,
    name: String,
    description: String,
    vanity_slug: Option<String>,
    icon_blob: Option<String>,
    banner_blob: Option<String>,
) -> Result<Space, String> {
    state
        .update_space(&space_id, name, description, vanity_slug, icon_blob, banner_blob)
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

pub fn run() {
    let _ = tracing_subscriber::fmt::try_init();
    let paths = AppPaths::default_system().expect("failed to resolve ChudCord data directory");
    let backend = Arc::new(AppBackend::open(paths).expect("failed to open ChudCord local backend"));
    let setup_backend = Arc::clone(&backend);

    tauri::Builder::default()
        .manage(backend)
        .setup(move |app| {
            let app_handle = app.handle().clone();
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
                                let _ = app_handle.emit(
                                    "chudcord://space-synced",
                                    SpaceSyncedPayload {
                                        space_id: space_id.0,
                                        new_events,
                                        spaces,
                                        profiles,
                                        snapshot,
                                    },
                                );
                            }
                        }
                        Ok(NetEvent::DmHandshakeReceived { dm_space_id, .. }) => {
                            if let (Ok(spaces), Ok(profiles), Ok(snapshot)) = (
                                backend_ref.db.list_spaces(),
                                backend_ref.profiles_hex_map(),
                                backend_ref.space_snapshot(&dm_space_id),
                            ) {
                                let _ = app_handle.emit(
                                    "chudcord://dm-received",
                                    SpaceSyncedPayload {
                                        space_id: dm_space_id.0,
                                        new_events: 1,
                                        spaces,
                                        profiles,
                                        snapshot,
                                    },
                                );
                            }
                        }
                        Ok(NetEvent::GroupDmInvited { space_id, .. }) => {
                            if let (Ok(spaces), Ok(profiles), Ok(snapshot)) = (
                                backend_ref.db.list_spaces(),
                                backend_ref.profiles_hex_map(),
                                backend_ref.space_snapshot(&space_id),
                            ) {
                                let _ = app_handle.emit(
                                    "chudcord://dm-received",
                                    SpaceSyncedPayload {
                                        space_id: space_id.0,
                                        new_events: 1,
                                        spaces,
                                        profiles,
                                        snapshot,
                                    },
                                );
                            }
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
            Ok(())
        })
        .register_uri_scheme_protocol("chudblob", |ctx, request| {
            let state = ctx.app_handle().state::<Arc<AppBackend>>();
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
            .send_message(&new_space.id.0, &text_ch.id.0, long_body.clone(), None)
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
            .send_message(&guild.id.0, &general.id.0, long_msg.clone(), None)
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
            .send_message(&guild.id.0, &general.id.0, "Original reply".into(), Some(msg_a.id.0.clone()))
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
            .send_message(&gdm.id.0, &gdm_ch.id.0, "Group DM live check".into(), None)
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
            .send_message(&guild.id.0, &general.id.0, "Offline guild msg 1".into(), None)
            .await
            .expect("off 1");
        let off_2 = backend_a
            .send_message(&guild.id.0, &general.id.0, "Offline guild msg 2".into(), None)
            .await
            .expect("off 2");
        let off_gdm = backend_a
            .send_message(&gdm.id.0, &gdm_ch.id.0, "Offline group DM msg".into(), None)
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
}