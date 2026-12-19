use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use chudcord_core::{
    crypto::SpaceKey,
    events::{EventId, EventPayload, Hlc, SyncEvent},
    identity::UserId,
    model::{
        AttachmentRef, BlobHash, Channel, ChannelId, ChannelKind, ChatMessage, Member, MessageId,
        PeerHint, PresenceStatus, Role, Space, SpaceId, UserProfile,
    },
};
use rusqlite::{params, Connection, OptionalExtension};

use crate::{StorageError, StorageResult};

/// Thread-safe SQLite database holding the signed CRDT event log + materialized views + FTS5 index.
#[derive(Clone)]
pub struct Database {
    conn: Arc<Mutex<Connection>>,
}

impl Database {
    pub fn open(path: &Path) -> StorageResult<Self> {
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        db.migrate()?;
        Ok(db)
    }

    pub fn open_in_memory() -> StorageResult<Self> {
        let conn = Connection::open_in_memory()?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        db.migrate()?;
        Ok(db)
    }

    fn migrate(&self) -> StorageResult<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS events (
                event_id TEXT PRIMARY KEY,
                space_id TEXT NOT NULL,
                hlc_ms INTEGER NOT NULL,
                hlc_logical INTEGER NOT NULL,
                author_id TEXT NOT NULL,
                raw_json TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_events_space_hlc
                ON events(space_id, hlc_ms, hlc_logical);

            CREATE TABLE IF NOT EXISTS spaces (
                space_id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                description TEXT NOT NULL,
                icon_blob TEXT,
                owner_id TEXT NOT NULL,
                is_dm INTEGER NOT NULL DEFAULT 0,
                dm_peer_id TEXT,
                current_epoch INTEGER NOT NULL DEFAULT 1,
                created_at_ms INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS space_keys (
                space_id TEXT NOT NULL,
                epoch INTEGER NOT NULL,
                key_bytes BLOB NOT NULL,
                PRIMARY KEY (space_id, epoch)
            );

            CREATE TABLE IF NOT EXISTS channels (
                channel_id TEXT PRIMARY KEY,
                space_id TEXT NOT NULL,
                name TEXT NOT NULL,
                topic TEXT NOT NULL,
                kind TEXT NOT NULL,
                position INTEGER NOT NULL DEFAULT 0,
                deleted INTEGER NOT NULL DEFAULT 0
            );
            CREATE INDEX IF NOT EXISTS idx_channels_space ON channels(space_id);

            CREATE TABLE IF NOT EXISTS members (
                space_id TEXT NOT NULL,
                user_id TEXT NOT NULL,
                role INTEGER NOT NULL DEFAULT 0,
                nickname TEXT,
                space_avatar_blob TEXT,
                x25519_public BLOB,
                endpoint_hint TEXT,
                joined_at_ms INTEGER NOT NULL,
                kicked INTEGER NOT NULL DEFAULT 0,
                PRIMARY KEY (space_id, user_id)
            );

            CREATE TABLE IF NOT EXISTS messages (
                message_id TEXT PRIMARY KEY,
                space_id TEXT NOT NULL,
                channel_id TEXT NOT NULL,
                author_id TEXT NOT NULL,
                content TEXT NOT NULL,
                reply_to TEXT,
                attachments_json TEXT NOT NULL,
                created_at_ms INTEGER NOT NULL,
                edited_at_ms INTEGER,
                deleted INTEGER NOT NULL DEFAULT 0
            );
            CREATE INDEX IF NOT EXISTS idx_messages_channel_time
                ON messages(channel_id, created_at_ms);

            CREATE VIRTUAL TABLE IF NOT EXISTS messages_fts USING fts5(
                message_id UNINDEXED,
                space_id UNINDEXED,
                channel_id UNINDEXED,
                content
            );

            CREATE TABLE IF NOT EXISTS reactions (
                message_id TEXT NOT NULL,
                emoji TEXT NOT NULL,
                user_id TEXT NOT NULL,
                PRIMARY KEY (message_id, emoji, user_id)
            );

            CREATE TABLE IF NOT EXISTS profiles (
                user_id TEXT PRIMARY KEY,
                display_name TEXT NOT NULL,
                handle TEXT NOT NULL,
                avatar_blob TEXT,
                avatar_mime TEXT,
                banner_blob TEXT,
                banner_color TEXT NOT NULL,
                bio TEXT NOT NULL,
                pronouns TEXT NOT NULL,
                accent_primary TEXT NOT NULL,
                accent_secondary TEXT NOT NULL,
                presence TEXT NOT NULL,
                custom_status_text TEXT NOT NULL,
                custom_status_emoji TEXT NOT NULL,
                updated_at_ms INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS peer_hints (
                space_id TEXT NOT NULL,
                endpoint_id TEXT NOT NULL,
                relay_url TEXT,
                direct_addrs_json TEXT NOT NULL,
                last_seen_ms INTEGER NOT NULL,
                PRIMARY KEY (space_id, endpoint_id)
            );
            "#,
        )?;
        Ok(())
    }

    /// Verify and idempotently apply a signed SyncEvent to the event log and materialized views.
    /// Returns `Ok(true)` if the event was newly inserted, `Ok(false)` if already known.
    pub fn apply_event(&self, event: &SyncEvent) -> StorageResult<bool> {
        event.verify()?;
        let raw_json = serde_json::to_string(event)
            .map_err(|e| StorageError::Serialization(e.to_string()))?;

        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;

        let inserted = tx.execute(
            "INSERT OR IGNORE INTO events (event_id, space_id, hlc_ms, hlc_logical, author_id, raw_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                event.event_id.0,
                event.space_id.0,
                event.hlc.physical_ms,
                event.hlc.logical as i64,
                event.author_id().to_hex(),
                raw_json
            ],
        )?;

        if inserted == 0 {
            tx.commit()?;
            return Ok(false);
        }

        let author_hex = event.author_id().to_hex();
        let ts = event.hlc.physical_ms;

        match &event.payload {
            EventPayload::SpaceCreated {
                name,
                description,
                is_dm,
                dm_peer_id,
                default_text_channel_id,
                default_voice_channel_id,
            } => {
                tx.execute(
                    "INSERT OR IGNORE INTO spaces
                     (space_id, name, description, owner_id, is_dm, dm_peer_id, current_epoch, created_at_ms)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7)",
                    params![
                        event.space_id.0,
                        name,
                        description,
                        author_hex,
                        if *is_dm { 1 } else { 0 },
                        dm_peer_id.map(|u| u.to_hex()),
                        ts
                    ],
                )?;
                tx.execute(
                    "INSERT OR IGNORE INTO members
                     (space_id, user_id, role, x25519_public, joined_at_ms, kicked)
                     VALUES (?1, ?2, ?3, ?4, ?5, 0)",
                    params![
                        event.space_id.0,
                        author_hex,
                        Role::Owner as i32,
                        event.author_cert.x25519_public.as_slice(),
                        ts
                    ],
                )?;
                tx.execute(
                    "INSERT OR IGNORE INTO channels
                     (channel_id, space_id, name, topic, kind, position, deleted)
                     VALUES (?1, ?2, ?3, ?4, 'text', 0, 0)",
                    params![
                        default_text_channel_id.0,
                        event.space_id.0,
                        if *is_dm { "direct-messages" } else { "general" },
                        if *is_dm {
                            "End-to-end encrypted direct messages"
                        } else {
                            "Welcome to your serverless ChudCord Space!"
                        }
                    ],
                )?;
                if let Some(vc_id) = default_voice_channel_id {
                    tx.execute(
                        "INSERT OR IGNORE INTO channels
                         (channel_id, space_id, name, topic, kind, position, deleted)
                         VALUES (?1, ?2, 'Lounge', 'Opus P2P Voice & Screen Share', 'voice', 1, 0)",
                        params![vc_id.0, event.space_id.0],
                    )?;
                }
            }
            EventPayload::SpaceUpdated {
                name,
                description,
                icon_blob,
            } => {
                tx.execute(
                    "UPDATE spaces SET name = ?1, description = ?2, icon_blob = ?3 WHERE space_id = ?4",
                    params![
                        name,
                        description,
                        icon_blob.as_ref().map(|b| &b.0),
                        event.space_id.0
                    ],
                )?;
            }
            EventPayload::ChannelCreated {
                channel_id,
                name,
                topic,
                kind,
                position,
            } => {
                let kind_str = match kind {
                    ChannelKind::Text => "text",
                    ChannelKind::Voice => "voice",
                };
                tx.execute(
                    "INSERT OR REPLACE INTO channels
                     (channel_id, space_id, name, topic, kind, position, deleted)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0)",
                    params![
                        channel_id.0,
                        event.space_id.0,
                        name,
                        topic,
                        kind_str,
                        position
                    ],
                )?;
            }
            EventPayload::ChannelUpdated {
                channel_id,
                name,
                topic,
            } => {
                tx.execute(
                    "UPDATE channels SET name = ?1, topic = ?2 WHERE channel_id = ?3 AND space_id = ?4",
                    params![name, topic, channel_id.0, event.space_id.0],
                )?;
            }
            EventPayload::ChannelDeleted { channel_id } => {
                tx.execute(
                    "UPDATE channels SET deleted = 1 WHERE channel_id = ?1 AND space_id = ?2",
                    params![channel_id.0, event.space_id.0],
                )?;
            }
            EventPayload::MemberJoined {
                user_id,
                role,
                x25519_public,
                endpoint_hint,
            } => {
                tx.execute(
                    "INSERT INTO members
                     (space_id, user_id, role, x25519_public, endpoint_hint, joined_at_ms, kicked)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0)
                     ON CONFLICT(space_id, user_id) DO UPDATE SET
                        x25519_public = excluded.x25519_public,
                        endpoint_hint = COALESCE(excluded.endpoint_hint, members.endpoint_hint),
                        kicked = 0",
                    params![
                        event.space_id.0,
                        user_id.to_hex(),
                        *role as i32,
                        x25519_public.as_slice(),
                        endpoint_hint,
                        ts
                    ],
                )?;
            }
            EventPayload::MemberRoleUpdated {
                target_user_id,
                role,
            } => {
                tx.execute(
                    "UPDATE members SET role = ?1 WHERE space_id = ?2 AND user_id = ?3",
                    params![*role as i32, event.space_id.0, target_user_id.to_hex()],
                )?;
            }
            EventPayload::MemberKicked { target_user_id } => {
                tx.execute(
                    "UPDATE members SET kicked = 1 WHERE space_id = ?1 AND user_id = ?2",
                    params![event.space_id.0, target_user_id.to_hex()],
                )?;
            }
            EventPayload::KeyEpochRotated { new_epoch, .. } => {
                tx.execute(
                    "UPDATE spaces SET current_epoch = MAX(current_epoch, ?1) WHERE space_id = ?2",
                    params![*new_epoch as i64, event.space_id.0],
                )?;
            }
            EventPayload::MessagePosted {
                message_id,
                channel_id,
                content,
                reply_to,
                attachments,
            } => {
                let att_json = serde_json::to_string(attachments)
                    .map_err(|e| StorageError::Serialization(e.to_string()))?;
                tx.execute(
                    "INSERT OR IGNORE INTO messages
                     (message_id, space_id, channel_id, author_id, content, reply_to, attachments_json, created_at_ms, deleted)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0)",
                    params![
                        message_id.0,
                        event.space_id.0,
                        channel_id.0,
                        author_hex,
                        content,
                        reply_to.as_ref().map(|r| &r.0),
                        att_json,
                        ts
                    ],
                )?;
                tx.execute(
                    "INSERT INTO messages_fts (message_id, space_id, channel_id, content)
                     VALUES (?1, ?2, ?3, ?4)",
                    params![message_id.0, event.space_id.0, channel_id.0, content],
                )?;
            }
            EventPayload::MessageEdited {
                message_id,
                new_content,
            } => {
                tx.execute(
                    "UPDATE messages SET content = ?1, edited_at_ms = ?2
                     WHERE message_id = ?3 AND author_id = ?4",
                    params![new_content, ts, message_id.0, author_hex],
                )?;
                tx.execute(
                    "DELETE FROM messages_fts WHERE message_id = ?1",
                    params![message_id.0],
                )?;
                tx.execute(
                    "INSERT INTO messages_fts (message_id, space_id, channel_id, content)
                     SELECT message_id, space_id, channel_id, content FROM messages WHERE message_id = ?1 AND deleted = 0",
                    params![message_id.0],
                )?;
            }
            EventPayload::MessageDeleted { message_id } => {
                tx.execute(
                    "UPDATE messages SET deleted = 1, content = '' WHERE message_id = ?1",
                    params![message_id.0],
                )?;
                tx.execute(
                    "DELETE FROM messages_fts WHERE message_id = ?1",
                    params![message_id.0],
                )?;
            }
            EventPayload::ReactionAdded { message_id, emoji } => {
                tx.execute(
                    "INSERT OR IGNORE INTO reactions (message_id, emoji, user_id) VALUES (?1, ?2, ?3)",
                    params![message_id.0, emoji, author_hex],
                )?;
            }
            EventPayload::ReactionRemoved { message_id, emoji } => {
                tx.execute(
                    "DELETE FROM reactions WHERE message_id = ?1 AND emoji = ?2 AND user_id = ?3",
                    params![message_id.0, emoji, author_hex],
                )?;
            }
            EventPayload::ProfileUpdated { profile } => {
                let existing_ts: Option<i64> = tx
                    .query_row(
                        "SELECT updated_at_ms FROM profiles WHERE user_id = ?1",
                        params![profile.user_id.to_hex()],
                        |r| r.get(0),
                    )
                    .optional()?;
                if existing_ts.map_or(true, |old| profile.updated_at_ms >= old) {
                    let presence_str = serde_json::to_string(&profile.presence)
                        .map_err(|e| StorageError::Serialization(e.to_string()))?;
                    tx.execute(
                        "INSERT OR REPLACE INTO profiles (
                            user_id, display_name, handle, avatar_blob, avatar_mime,
                            banner_blob, banner_color, bio, pronouns, accent_primary,
                            accent_secondary, presence, custom_status_text, custom_status_emoji,
                            updated_at_ms
                        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
                        params![
                            profile.user_id.to_hex(),
                            profile.display_name,
                            profile.handle,
                            profile.avatar_blob.as_ref().map(|b| &b.0),
                            profile.avatar_mime,
                            profile.banner_blob.as_ref().map(|b| &b.0),
                            profile.banner_color,
                            profile.bio,
                            profile.pronouns,
                            profile.accent_primary,
                            profile.accent_secondary,
                            presence_str,
                            profile.custom_status_text,
                            profile.custom_status_emoji,
                            profile.updated_at_ms
                        ],
                    )?;
                }
            }
            EventPayload::SpaceMemberProfileUpdated { member_profile } => {
                tx.execute(
                    "UPDATE members SET nickname = ?1, space_avatar_blob = ?2
                     WHERE space_id = ?3 AND user_id = ?4",
                    params![
                        member_profile.nickname,
                        member_profile.avatar_blob.as_ref().map(|b| &b.0),
                        event.space_id.0,
                        author_hex
                    ],
                )?;
            }
        }

        tx.commit()?;
        Ok(true)
    }

    pub fn upsert_profile_local(&self, profile: &UserProfile) -> StorageResult<()> {
        let conn = self.conn.lock().unwrap();
        let presence_str = serde_json::to_string(&profile.presence)
            .map_err(|e| StorageError::Serialization(e.to_string()))?;
        conn.execute(
            "INSERT OR REPLACE INTO profiles (
                user_id, display_name, handle, avatar_blob, avatar_mime,
                banner_blob, banner_color, bio, pronouns, accent_primary,
                accent_secondary, presence, custom_status_text, custom_status_emoji,
                updated_at_ms
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                profile.user_id.to_hex(),
                profile.display_name,
                profile.handle,
                profile.avatar_blob.as_ref().map(|b| &b.0),
                profile.avatar_mime,
                profile.banner_blob.as_ref().map(|b| &b.0),
                profile.banner_color,
                profile.bio,
                profile.pronouns,
                profile.accent_primary,
                profile.accent_secondary,
                presence_str,
                profile.custom_status_text,
                profile.custom_status_emoji,
                profile.updated_at_ms
            ],
        )?;
        Ok(())
    }

    pub fn save_space_key(&self, space_id: &SpaceId, key: &SpaceKey) -> StorageResult<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR REPLACE INTO space_keys (space_id, epoch, key_bytes) VALUES (?1, ?2, ?3)",
            params![space_id.0, key.epoch as i64, key.key_bytes.as_slice()],
        )?;
        Ok(())
    }

    pub fn get_space_key(&self, space_id: &SpaceId, epoch: u32) -> StorageResult<Option<SpaceKey>> {
        let conn = self.conn.lock().unwrap();
        let bytes: Option<Vec<u8>> = conn
            .query_row(
                "SELECT key_bytes FROM space_keys WHERE space_id = ?1 AND epoch = ?2",
                params![space_id.0, epoch as i64],
                |r| r.get(0),
            )
            .optional()?;
        Ok(bytes.and_then(|b| {
            let arr: [u8; 32] = b.try_into().ok()?;
            Some(SpaceKey {
                epoch,
                key_bytes: arr,
            })
        }))
    }

    pub fn get_latest_space_key(&self, space_id: &SpaceId) -> StorageResult<Option<SpaceKey>> {
        let conn = self.conn.lock().unwrap();
        let row: Option<(i64, Vec<u8>)> = conn
            .query_row(
                "SELECT epoch, key_bytes FROM space_keys WHERE space_id = ?1 ORDER BY epoch DESC LIMIT 1",
                params![space_id.0],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        Ok(row.and_then(|(epoch, b)| {
            let arr: [u8; 32] = b.try_into().ok()?;
            Some(SpaceKey {
                epoch: epoch as u32,
                key_bytes: arr,
            })
        }))
    }

    pub fn ensure_placeholder_space(
        &self,
        space_id: &SpaceId,
        name: &str,
        owner_id: UserId,
        is_dm: bool,
        dm_peer_id: Option<UserId>,
        epoch: u32,
    ) -> StorageResult<()> {
        let conn = self.conn.lock().unwrap();
        let now = chrono::Utc::now().timestamp_millis();
        conn.execute(
            "INSERT OR IGNORE INTO spaces
             (space_id, name, description, owner_id, is_dm, dm_peer_id, current_epoch, created_at_ms)
             VALUES (?1, ?2, '', ?3, ?4, ?5, ?6, ?7)",
            params![
                space_id.0,
                name,
                owner_id.to_hex(),
                if is_dm { 1 } else { 0 },
                dm_peer_id.map(|u| u.to_hex()),
                epoch as i64,
                now
            ],
        )?;
        Ok(())
    }

    pub fn upsert_peer_hint(&self, space_id: &SpaceId, hint: &PeerHint) -> StorageResult<()> {
        let conn = self.conn.lock().unwrap();
        let direct_json = serde_json::to_string(&hint.direct_addrs)
            .map_err(|e| StorageError::Serialization(e.to_string()))?;
        let now = chrono::Utc::now().timestamp_millis();
        conn.execute(
            "INSERT OR REPLACE INTO peer_hints
             (space_id, endpoint_id, relay_url, direct_addrs_json, last_seen_ms)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                space_id.0,
                hint.endpoint_id,
                hint.relay_url,
                direct_json,
                now
            ],
        )?;
        Ok(())
    }

    pub fn list_peer_hints(&self, space_id: &SpaceId) -> StorageResult<Vec<PeerHint>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT endpoint_id, relay_url, direct_addrs_json FROM peer_hints
             WHERE space_id = ?1 ORDER BY last_seen_ms DESC",
        )?;
        let rows = stmt.query_map(params![space_id.0], |r| {
            let endpoint_id: String = r.get(0)?;
            let relay_url: Option<String> = r.get(1)?;
            let direct_json: String = r.get(2)?;
            let direct_addrs: Vec<String> =
                serde_json::from_str(&direct_json).unwrap_or_default();
            Ok(PeerHint {
                endpoint_id,
                relay_url,
                direct_addrs,
            })
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn list_spaces(&self) -> StorageResult<Vec<Space>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT space_id, name, description, icon_blob, owner_id, is_dm, dm_peer_id, current_epoch, created_at_ms
             FROM spaces ORDER BY is_dm ASC, created_at_ms ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            let space_id: String = r.get(0)?;
            let name: String = r.get(1)?;
            let description: String = r.get(2)?;
            let icon_blob: Option<String> = r.get(3)?;
            let owner_hex: String = r.get(4)?;
            let is_dm: i64 = r.get(5)?;
            let dm_peer_hex: Option<String> = r.get(6)?;
            let current_epoch: i64 = r.get(7)?;
            let created_at_ms: i64 = r.get(8)?;
            Ok((
                space_id,
                name,
                description,
                icon_blob,
                owner_hex,
                is_dm != 0,
                dm_peer_hex,
                current_epoch as u32,
                created_at_ms,
            ))
        })?;

        let mut spaces = Vec::new();
        for row in rows {
            let (id, name, description, icon_blob, owner_hex, is_dm, dm_peer_hex, current_epoch, created_at_ms) = row?;
            if let Ok(owner_id) = UserId::from_hex(&owner_hex) {
                let dm_peer_id = dm_peer_hex.and_then(|h| UserId::from_hex(&h).ok());
                spaces.push(Space {
                    id: SpaceId(id),
                    name,
                    description,
                    icon_blob: icon_blob.map(BlobHash),
                    owner_id,
                    is_dm,
                    dm_peer_id,
                    current_epoch,
                    created_at_ms,
                });
            }
        }
        Ok(spaces)
    }

    pub fn list_channels(&self, space_id: &SpaceId) -> StorageResult<Vec<Channel>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT channel_id, space_id, name, topic, kind, position
             FROM channels WHERE space_id = ?1 AND deleted = 0
             ORDER BY kind ASC, position ASC, name ASC",
        )?;
        let rows = stmt.query_map(params![space_id.0], |r| {
            let id: String = r.get(0)?;
            let sp: String = r.get(1)?;
            let name: String = r.get(2)?;
            let topic: String = r.get(3)?;
            let kind_str: String = r.get(4)?;
            let position: i32 = r.get(5)?;
            Ok(Channel {
                id: ChannelId(id),
                space_id: SpaceId(sp),
                name,
                topic,
                kind: if kind_str == "voice" {
                    ChannelKind::Voice
                } else {
                    ChannelKind::Text
                },
                position,
            })
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn list_members(&self, space_id: &SpaceId) -> StorageResult<Vec<Member>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT space_id, user_id, role, nickname, space_avatar_blob, x25519_public, endpoint_hint, joined_at_ms
             FROM members WHERE space_id = ?1 AND kicked = 0
             ORDER BY role DESC, joined_at_ms ASC",
        )?;
        let rows = stmt.query_map(params![space_id.0], |r| {
            let sp: String = r.get(0)?;
            let user_hex: String = r.get(1)?;
            let role_int: i32 = r.get(2)?;
            let nickname: Option<String> = r.get(3)?;
            let space_avatar_blob: Option<String> = r.get(4)?;
            let x25519_bytes: Option<Vec<u8>> = r.get(5)?;
            let endpoint_hint: Option<String> = r.get(6)?;
            let joined_at_ms: i64 = r.get(7)?;
            Ok((
                sp,
                user_hex,
                role_int,
                nickname,
                space_avatar_blob,
                x25519_bytes,
                endpoint_hint,
                joined_at_ms,
            ))
        })?;

        let mut members = Vec::new();
        for row in rows {
            let (sp, user_hex, role_int, nickname, space_avatar_blob, x25519_bytes, endpoint_hint, joined_at_ms) = row?;
            if let Ok(user_id) = UserId::from_hex(&user_hex) {
                let role = match role_int {
                    2 => Role::Owner,
                    1 => Role::Admin,
                    _ => Role::Member,
                };
                let x25519_public = x25519_bytes.and_then(|b| b.try_into().ok());
                members.push(Member {
                    space_id: SpaceId(sp),
                    user_id,
                    role,
                    nickname,
                    space_avatar_blob: space_avatar_blob.map(BlobHash),
                    x25519_public,
                    endpoint_hint,
                    joined_at_ms,
                });
            }
        }
        Ok(members)
    }

    pub fn list_messages(
        &self,
        channel_id: &ChannelId,
        limit: usize,
    ) -> StorageResult<Vec<ChatMessage>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT message_id, space_id, channel_id, author_id, content, reply_to, attachments_json, created_at_ms, edited_at_ms, deleted
             FROM messages
             WHERE channel_id = ?1 AND deleted = 0
             ORDER BY created_at_ms ASC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![channel_id.0, limit as i64], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, Option<String>>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, i64>(7)?,
                r.get::<_, Option<i64>>(8)?,
                r.get::<_, i64>(9)? != 0,
            ))
        })?;

        let mut messages = Vec::new();
        for row in rows {
            let (id, sp, ch, author_hex, content, reply_to, att_json, created_at_ms, edited_at_ms, deleted) = row?;
            if let Ok(author_id) = UserId::from_hex(&author_hex) {
                let attachments: Vec<AttachmentRef> =
                    serde_json::from_str(&att_json).unwrap_or_default();
                let reactions = Self::load_reactions_locked(&conn, &id)?;
                messages.push(ChatMessage {
                    id: MessageId(id),
                    space_id: SpaceId(sp),
                    channel_id: ChannelId(ch),
                    author_id,
                    content,
                    reply_to: reply_to.map(MessageId),
                    attachments,
                    reactions,
                    created_at_ms,
                    edited_at_ms,
                    deleted,
                });
            }
        }
        Ok(messages)
    }

    fn load_reactions_locked(
        conn: &Connection,
        message_id: &str,
    ) -> StorageResult<BTreeMap<String, Vec<UserId>>> {
        let mut stmt = conn.prepare(
            "SELECT emoji, user_id FROM reactions WHERE message_id = ?1 ORDER BY emoji ASC",
        )?;
        let rows = stmt.query_map(params![message_id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?;
        let mut map: BTreeMap<String, Vec<UserId>> = BTreeMap::new();
        for row in rows {
            let (emoji, user_hex) = row?;
            if let Ok(uid) = UserId::from_hex(&user_hex) {
                map.entry(emoji).or_default().push(uid);
            }
        }
        Ok(map)
    }

    /// Full-text search across messages in a Space via SQLite FTS5.
    pub fn search_messages(
        &self,
        space_id: &SpaceId,
        query: &str,
        limit: usize,
    ) -> StorageResult<Vec<ChatMessage>> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }
        let sanitized = trimmed.replace('"', "");
        let fts_query = format!("\"{sanitized}\"*");
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT m.message_id, m.space_id, m.channel_id, m.author_id, m.content, m.reply_to,
                    m.attachments_json, m.created_at_ms, m.edited_at_ms, m.deleted
             FROM messages_fts f
             JOIN messages m ON m.message_id = f.message_id
             WHERE f.space_id = ?1 AND messages_fts MATCH ?2 AND m.deleted = 0
             ORDER BY m.created_at_ms DESC
             LIMIT ?3",
        )?;
        let rows = stmt.query_map(params![space_id.0, fts_query, limit as i64], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, Option<String>>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, i64>(7)?,
                r.get::<_, Option<i64>>(8)?,
                r.get::<_, i64>(9)? != 0,
            ))
        })?;

        let mut results = Vec::new();
        for row in rows {
            let (id, sp, ch, author_hex, content, reply_to, att_json, created_at_ms, edited_at_ms, deleted) = row?;
            if let Ok(author_id) = UserId::from_hex(&author_hex) {
                let attachments: Vec<AttachmentRef> =
                    serde_json::from_str(&att_json).unwrap_or_default();
                let reactions = Self::load_reactions_locked(&conn, &id)?;
                results.push(ChatMessage {
                    id: MessageId(id),
                    space_id: SpaceId(sp),
                    channel_id: ChannelId(ch),
                    author_id,
                    content,
                    reply_to: reply_to.map(MessageId),
                    attachments,
                    reactions,
                    created_at_ms,
                    edited_at_ms,
                    deleted,
                });
            }
        }
        Ok(results)
    }

    pub fn list_profiles(&self) -> StorageResult<BTreeMap<UserId, UserProfile>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT user_id, display_name, handle, avatar_blob, avatar_mime, banner_blob,
                    banner_color, bio, pronouns, accent_primary, accent_secondary, presence,
                    custom_status_text, custom_status_emoji, updated_at_ms
             FROM profiles",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, Option<String>>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, String>(7)?,
                r.get::<_, String>(8)?,
                r.get::<_, String>(9)?,
                r.get::<_, String>(10)?,
                r.get::<_, String>(11)?,
                r.get::<_, String>(12)?,
                r.get::<_, String>(13)?,
                r.get::<_, i64>(14)?,
            ))
        })?;

        let mut map = BTreeMap::new();
        for row in rows {
            let (
                uid_hex,
                display_name,
                handle,
                avatar_blob,
                avatar_mime,
                banner_blob,
                banner_color,
                bio,
                pronouns,
                accent_primary,
                accent_secondary,
                presence_str,
                custom_status_text,
                custom_status_emoji,
                updated_at_ms,
            ) = row?;
            if let Ok(user_id) = UserId::from_hex(&uid_hex) {
                let presence: PresenceStatus =
                    serde_json::from_str(&presence_str).unwrap_or(PresenceStatus::Online);
                map.insert(
                    user_id,
                    UserProfile {
                        user_id,
                        display_name,
                        handle,
                        avatar_blob: avatar_blob.map(BlobHash),
                        avatar_mime,
                        banner_blob: banner_blob.map(BlobHash),
                        banner_color,
                        bio,
                        pronouns,
                        accent_primary,
                        accent_secondary,
                        presence,
                        custom_status_text,
                        custom_status_emoji,
                        updated_at_ms,
                    },
                );
            }
        }
        Ok(map)
    }

    pub fn last_hlc(&self, space_id: &SpaceId) -> StorageResult<Option<Hlc>> {
        let conn = self.conn.lock().unwrap();
        let row: Option<(i64, i64)> = conn
            .query_row(
                "SELECT hlc_ms, hlc_logical FROM events WHERE space_id = ?1
                 ORDER BY hlc_ms DESC, hlc_logical DESC LIMIT 1",
                params![space_id.0],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        Ok(row.map(|(ms, logical)| Hlc {
            physical_ms: ms,
            logical: logical as u32,
        }))
    }

    pub fn list_event_ids(&self, space_id: &SpaceId) -> StorageResult<Vec<EventId>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT event_id FROM events WHERE space_id = ?1 ORDER BY hlc_ms ASC, hlc_logical ASC",
        )?;
        let rows = stmt.query_map(params![space_id.0], |r| Ok(EventId(r.get(0)?)))?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn load_events_not_in(
        &self,
        space_id: &SpaceId,
        known_ids: &[EventId],
    ) -> StorageResult<Vec<SyncEvent>> {
        let known_set: std::collections::HashSet<&str> =
            known_ids.iter().map(|e| e.0.as_str()).collect();
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT event_id, raw_json FROM events WHERE space_id = ?1
             ORDER BY hlc_ms ASC, hlc_logical ASC",
        )?;
        let rows = stmt.query_map(params![space_id.0], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (id, json) = row?;
            if !known_set.contains(id.as_str()) {
                if let Ok(ev) = serde_json::from_str::<SyncEvent>(&json) {
                    out.push(ev);
                }
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chudcord_core::identity::LocalIdentity;

    #[test]
    fn event_log_projection_and_fts_search() {
        let db = Database::open_in_memory().expect("db");
        let alice = LocalIdentity::generate("AlicePC");
        let space_id = SpaceId::new();
        let general_id = ChannelId::new();
        let voice_id = ChannelId::new();

        let create_ev = SyncEvent::create_signed(
            &alice,
            space_id.clone(),
            Hlc::tick(None),
            EventPayload::SpaceCreated {
                name: "Chud HQ".into(),
                description: "Testing space".into(),
                is_dm: false,
                dm_peer_id: None,
                default_text_channel_id: general_id.clone(),
                default_voice_channel_id: Some(voice_id),
            },
        )
        .unwrap();
        assert!(db.apply_event(&create_ev).unwrap());
        assert!(!db.apply_event(&create_ev).unwrap()); // idempotent!

        let msg_id = MessageId::new();
        let msg_ev = SyncEvent::create_signed(
            &alice,
            space_id.clone(),
            Hlc::tick(Some(create_ev.hlc)),
            EventPayload::MessagePosted {
                message_id: msg_id.clone(),
                channel_id: general_id.clone(),
                content: "Serverless Rust voice chat is ridiculously fast".into(),
                reply_to: None,
                attachments: vec![],
            },
        )
        .unwrap();
        db.apply_event(&msg_ev).unwrap();

        let react_ev = SyncEvent::create_signed(
            &alice,
            space_id.clone(),
            Hlc::tick(Some(msg_ev.hlc)),
            EventPayload::ReactionAdded {
                message_id: msg_id,
                emoji: "🔥".into(),
            },
        )
        .unwrap();
        db.apply_event(&react_ev).unwrap();

        let msgs = db.list_messages(&general_id, 50).unwrap();
        assert_eq!(msgs.len(), 1);
        assert_eq!(msgs[0].reactions.get("🔥").map(Vec::len), Some(1));

        let hits = db.search_messages(&space_id, "serverless", 20).unwrap();
        assert_eq!(hits.len(), 1);
    }
}
