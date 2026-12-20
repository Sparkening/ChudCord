use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use chudcord_core::{
    crypto::SpaceKey,
    events::{EventId, EventPayload, Hlc, SyncEvent},
    identity::UserId,
    model::{
        AttachmentRef, BlobHash, BlobTransferRecord, BlobTransferState, Channel, ChannelId,
        ChannelKind, ChatMessage, CustomEmoji, CustomSticker, EmojiId, FolderId, GuildRole,
        Member, MessageId, PeerHint, Poll, PollId, PollOption, PresenceStatus, Role, RoleId,
        ServerFolder, SoundboardClip, SoundboardClipId, Space, SpaceId, StickerId, UserProfile,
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

    fn add_column_if_missing(
        conn: &Connection,
        table: &str,
        col: &str,
        def: &str,
    ) -> StorageResult<()> {
        let pragma = format!("PRAGMA table_info({table})");
        let mut stmt = conn.prepare(&pragma)?;
        let cols: Vec<String> = stmt
            .query_map([], |r| r.get(1))?
            .filter_map(Result::ok)
            .collect();
        drop(stmt);
        if !cols.iter().any(|c| c == col) {
            let alter = format!("ALTER TABLE {table} ADD COLUMN {col} {def}");
            conn.execute_batch(&alter)?;
        }
        Ok(())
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

        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version < 2 {
            // Backward-compatible v1 -> v2 column additions
            Self::add_column_if_missing(&conn, "spaces", "banner_blob", "TEXT")?;
            Self::add_column_if_missing(&conn, "spaces", "vanity_slug", "TEXT")?;
            Self::add_column_if_missing(
                &conn,
                "spaces",
                "is_group_dm",
                "INTEGER NOT NULL DEFAULT 0",
            )?;

            Self::add_column_if_missing(&conn, "channels", "category_id", "TEXT")?;
            Self::add_column_if_missing(&conn, "channels", "parent_channel_id", "TEXT")?;
            Self::add_column_if_missing(
                &conn,
                "channels",
                "bitrate_kbps",
                "INTEGER NOT NULL DEFAULT 96",
            )?;

            Self::add_column_if_missing(&conn, "members", "space_banner_blob", "TEXT")?;
            Self::add_column_if_missing(&conn, "members", "space_bio", "TEXT")?;

            Self::add_column_if_missing(
                &conn,
                "messages",
                "pinned",
                "INTEGER NOT NULL DEFAULT 0",
            )?;
            Self::add_column_if_missing(&conn, "messages", "thread_id", "TEXT")?;
            Self::add_column_if_missing(&conn, "messages", "poll_id", "TEXT")?;

            Self::add_column_if_missing(
                &conn,
                "reactions",
                "is_super",
                "INTEGER NOT NULL DEFAULT 0",
            )?;

            Self::add_column_if_missing(&conn, "profiles", "avatar_decoration", "TEXT")?;
            Self::add_column_if_missing(&conn, "profiles", "profile_effect", "TEXT")?;

            conn.execute_batch(
                r#"
                CREATE TABLE IF NOT EXISTS guild_roles (
                    role_id TEXT PRIMARY KEY,
                    space_id TEXT NOT NULL,
                    name TEXT NOT NULL,
                    color_rgb INTEGER NOT NULL DEFAULT 0,
                    hoisted INTEGER NOT NULL DEFAULT 0,
                    position INTEGER NOT NULL DEFAULT 0,
                    permissions INTEGER NOT NULL DEFAULT 0,
                    mentionable INTEGER NOT NULL DEFAULT 0
                );
                CREATE INDEX IF NOT EXISTS idx_guild_roles_space ON guild_roles(space_id);

                CREATE TABLE IF NOT EXISTS member_guild_roles (
                    space_id TEXT NOT NULL,
                    user_id TEXT NOT NULL,
                    role_id TEXT NOT NULL,
                    PRIMARY KEY (space_id, user_id, role_id)
                );
                CREATE INDEX IF NOT EXISTS idx_member_guild_roles_space
                    ON member_guild_roles(space_id, user_id);

                CREATE TABLE IF NOT EXISTS server_folders (
                    folder_id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    color_rgb INTEGER NOT NULL DEFAULT 0,
                    position INTEGER NOT NULL DEFAULT 0,
                    space_ids_json TEXT NOT NULL DEFAULT '[]'
                );

                CREATE TABLE IF NOT EXISTS custom_emojis (
                    emoji_id TEXT PRIMARY KEY,
                    space_id TEXT NOT NULL,
                    name TEXT NOT NULL,
                    blob_hash TEXT NOT NULL,
                    mime TEXT NOT NULL,
                    animated INTEGER NOT NULL DEFAULT 0,
                    created_by TEXT NOT NULL,
                    created_at_ms INTEGER NOT NULL
                );
                CREATE INDEX IF NOT EXISTS idx_custom_emojis_space ON custom_emojis(space_id);

                CREATE TABLE IF NOT EXISTS custom_stickers (
                    sticker_id TEXT PRIMARY KEY,
                    space_id TEXT NOT NULL,
                    name TEXT NOT NULL,
                    description TEXT NOT NULL,
                    tags TEXT NOT NULL,
                    blob_hash TEXT NOT NULL,
                    mime TEXT NOT NULL,
                    animated INTEGER NOT NULL DEFAULT 0,
                    created_by TEXT NOT NULL,
                    created_at_ms INTEGER NOT NULL
                );
                CREATE INDEX IF NOT EXISTS idx_custom_stickers_space ON custom_stickers(space_id);

                CREATE TABLE IF NOT EXISTS soundboard_clips (
                    clip_id TEXT PRIMARY KEY,
                    space_id TEXT NOT NULL,
                    name TEXT NOT NULL,
                    emoji TEXT NOT NULL,
                    blob_hash TEXT NOT NULL,
                    mime TEXT NOT NULL,
                    duration_ms INTEGER NOT NULL DEFAULT 0,
                    volume_pct INTEGER NOT NULL DEFAULT 100,
                    created_by TEXT NOT NULL,
                    created_at_ms INTEGER NOT NULL
                );
                CREATE INDEX IF NOT EXISTS idx_soundboard_clips_space ON soundboard_clips(space_id);

                CREATE TABLE IF NOT EXISTS polls (
                    poll_id TEXT PRIMARY KEY,
                    space_id TEXT NOT NULL,
                    channel_id TEXT NOT NULL,
                    message_id TEXT NOT NULL,
                    question TEXT NOT NULL,
                    options_json TEXT NOT NULL,
                    allow_multiselect INTEGER NOT NULL DEFAULT 0,
                    expires_at_ms INTEGER,
                    closed INTEGER NOT NULL DEFAULT 0,
                    created_at_ms INTEGER NOT NULL
                );
                CREATE INDEX IF NOT EXISTS idx_polls_channel ON polls(channel_id);

                CREATE TABLE IF NOT EXISTS poll_votes (
                    poll_id TEXT NOT NULL,
                    user_id TEXT NOT NULL,
                    option_index INTEGER NOT NULL,
                    PRIMARY KEY (poll_id, user_id, option_index)
                );

                CREATE TABLE IF NOT EXISTS blob_transfers (
                    blob_hash TEXT PRIMARY KEY,
                    space_id TEXT,
                    filename TEXT NOT NULL,
                    total_bytes INTEGER NOT NULL,
                    chunk_size INTEGER NOT NULL,
                    total_chunks INTEGER NOT NULL,
                    completed_chunks INTEGER NOT NULL DEFAULT 0,
                    bitmap BLOB NOT NULL,
                    state TEXT NOT NULL,
                    updated_at_ms INTEGER NOT NULL
                );
                "#,
            )?;
            conn.pragma_update(None, "user_version", 2)?;
        }

        if version < 3 {
            Self::add_column_if_missing(&conn, "profiles", "display_name_style", "TEXT")?;
            Self::add_column_if_missing(&conn, "profiles", "profile_frame", "TEXT")?;
            Self::add_column_if_missing(&conn, "profiles", "typing_style", "TEXT")?;
            Self::add_column_if_missing(&conn, "profiles", "custom_typing_text", "TEXT")?;
            Self::add_column_if_missing(&conn, "members", "space_avatar_decoration", "TEXT")?;
            Self::add_column_if_missing(&conn, "members", "space_profile_frame", "TEXT")?;
            conn.pragma_update(None, "user_version", 3)?;
        }

        if version < 4 {
            Self::add_column_if_missing(&conn, "spaces", "splash_blob", "TEXT")?;
            conn.pragma_update(None, "user_version", 4)?;
        }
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
                    "INSERT INTO spaces
                     (space_id, name, description, owner_id, is_dm, dm_peer_id, current_epoch, created_at_ms)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7)
                     ON CONFLICT(space_id) DO UPDATE SET
                        name = excluded.name,
                        description = excluded.description,
                        owner_id = excluded.owner_id,
                        is_dm = excluded.is_dm,
                        dm_peer_id = COALESCE(excluded.dm_peer_id, spaces.dm_peer_id),
                        created_at_ms = excluded.created_at_ms",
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
                tx.execute(
                    "INSERT OR REPLACE INTO channels
                     (channel_id, space_id, name, topic, kind, position, deleted)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0)",
                    params![
                        channel_id.0,
                        event.space_id.0,
                        name,
                        topic,
                        kind.as_str(),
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
                // Automatically register PeerHint if endpoint_hint contains JSON PeerHint or bare EndpointId!
                if let Some(ref raw_hint) = endpoint_hint {
                    let parsed = serde_json::from_str::<PeerHint>(raw_hint).unwrap_or_else(|_| PeerHint {
                        endpoint_id: raw_hint.clone(),
                        relay_url: None,
                        direct_addrs: vec![],
                    });
                    if !parsed.endpoint_id.trim().is_empty() {
                        let direct_json =
                            serde_json::to_string(&parsed.direct_addrs).unwrap_or_else(|_| "[]".into());
                        let _ = tx.execute(
                            "INSERT OR REPLACE INTO peer_hints
                             (space_id, endpoint_id, relay_url, direct_addrs_json, last_seen_ms)
                             VALUES (?1, ?2, ?3, ?4, ?5)",
                            params![
                                event.space_id.0,
                                parsed.endpoint_id,
                                parsed.relay_url,
                                direct_json,
                                ts
                            ],
                        );
                    }
                }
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
                            avatar_decoration, profile_effect, display_name_style, profile_frame,
                            typing_style, custom_typing_text, updated_at_ms
                        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21)",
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
                            profile.avatar_decoration,
                            profile.profile_effect,
                            profile.display_name_style,
                            profile.profile_frame,
                            profile.typing_style,
                            profile.custom_typing_text,
                            profile.updated_at_ms
                        ],
                    )?;
                }
            }
            EventPayload::SpaceMemberProfileUpdated { member_profile } => {
                tx.execute(
                    "UPDATE members
                     SET nickname = ?1, space_avatar_blob = ?2, space_banner_blob = ?3, space_bio = ?4,
                         space_avatar_decoration = ?5, space_profile_frame = ?6
                     WHERE space_id = ?7 AND user_id = ?8",
                    params![
                        member_profile.nickname,
                        member_profile.avatar_blob.as_ref().map(|b| &b.0),
                        member_profile.banner_blob.as_ref().map(|b| &b.0),
                        member_profile.bio,
                        member_profile.avatar_decoration,
                        member_profile.profile_frame,
                        event.space_id.0,
                        author_hex
                    ],
                )?;
            }
            EventPayload::SpaceBrandingUpdated {
                banner_blob,
                splash_blob,
                vanity_slug,
            } => {
                tx.execute(
                    "UPDATE spaces SET banner_blob = ?1, splash_blob = ?2, vanity_slug = ?3 WHERE space_id = ?4",
                    params![
                        banner_blob.as_ref().map(|b| &b.0),
                        splash_blob.as_ref().map(|b| &b.0),
                        vanity_slug,
                        event.space_id.0
                    ],
                )?;
            }
            EventPayload::GroupDmCreated {
                name,
                member_ids,
                default_text_channel_id,
                default_voice_channel_id,
            } => {
                tx.execute(
                    "INSERT INTO spaces
                     (space_id, name, description, owner_id, is_dm, is_group_dm, dm_peer_id, current_epoch, created_at_ms)
                     VALUES (?1, ?2, 'Encrypted Group DM', ?3, 1, 1, NULL, 1, ?4)
                     ON CONFLICT(space_id) DO UPDATE SET
                        name = excluded.name,
                        description = excluded.description,
                        owner_id = excluded.owner_id,
                        is_dm = 1,
                        is_group_dm = 1,
                        created_at_ms = excluded.created_at_ms",
                    params![event.space_id.0, name, author_hex, ts],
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
                for mid in member_ids {
                    tx.execute(
                        "INSERT OR IGNORE INTO members
                         (space_id, user_id, role, joined_at_ms, kicked)
                         VALUES (?1, ?2, ?3, ?4, 0)",
                        params![event.space_id.0, mid.to_hex(), Role::Member as i32, ts],
                    )?;
                }
                tx.execute(
                    "INSERT OR IGNORE INTO channels
                     (channel_id, space_id, name, topic, kind, position, deleted)
                     VALUES (?1, ?2, 'group-dm', 'End-to-end encrypted group conversation', 'text', 0, 0)",
                    params![default_text_channel_id.0, event.space_id.0],
                )?;
                if let Some(vc_id) = default_voice_channel_id {
                    tx.execute(
                        "INSERT OR IGNORE INTO channels
                         (channel_id, space_id, name, topic, kind, position, deleted)
                         VALUES (?1, ?2, 'Group Call', 'Opus P2P Voice & Screen Share', 'voice', 1, 0)",
                        params![vc_id.0, event.space_id.0],
                    )?;
                }
            }
            EventPayload::ChannelHierarchyUpdated {
                channel_id,
                category_id,
                position,
                bitrate_kbps,
            } => {
                tx.execute(
                    "UPDATE channels SET category_id = ?1, position = ?2, bitrate_kbps = ?3
                     WHERE channel_id = ?4 AND space_id = ?5",
                    params![
                        category_id.as_ref().map(|c| &c.0),
                        position,
                        *bitrate_kbps as i64,
                        channel_id.0,
                        event.space_id.0
                    ],
                )?;
            }
            EventPayload::ThreadCreated {
                thread_id,
                parent_channel_id,
                starter_message_id,
                name,
            } => {
                tx.execute(
                    "INSERT OR REPLACE INTO channels
                     (channel_id, space_id, name, topic, kind, position, deleted, parent_channel_id)
                     VALUES (?1, ?2, ?3, '', 'thread', 0, 0, ?4)",
                    params![thread_id.0, event.space_id.0, name, parent_channel_id.0],
                )?;
                if let Some(msg_id) = starter_message_id {
                    tx.execute(
                        "UPDATE messages SET thread_id = ?1 WHERE message_id = ?2 AND space_id = ?3",
                        params![thread_id.0, msg_id.0, event.space_id.0],
                    )?;
                }
            }
            EventPayload::GuildRoleUpserted { role } => {
                tx.execute(
                    "INSERT OR REPLACE INTO guild_roles
                     (role_id, space_id, name, color_rgb, hoisted, position, permissions, mentionable)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![
                        role.id.0,
                        event.space_id.0,
                        role.name,
                        role.color_rgb as i64,
                        if role.hoisted { 1 } else { 0 },
                        role.position,
                        role.permissions as i64,
                        if role.mentionable { 1 } else { 0 }
                    ],
                )?;
            }
            EventPayload::GuildRoleDeleted { role_id } => {
                tx.execute(
                    "DELETE FROM member_guild_roles WHERE space_id = ?1 AND role_id = ?2",
                    params![event.space_id.0, role_id.0],
                )?;
                tx.execute(
                    "DELETE FROM guild_roles WHERE space_id = ?1 AND role_id = ?2",
                    params![event.space_id.0, role_id.0],
                )?;
            }
            EventPayload::MemberGuildRolesSet {
                target_user_id,
                role_ids,
            } => {
                let target_hex = target_user_id.to_hex();
                tx.execute(
                    "DELETE FROM member_guild_roles WHERE space_id = ?1 AND user_id = ?2",
                    params![event.space_id.0, target_hex],
                )?;
                for rid in role_ids {
                    tx.execute(
                        "INSERT OR IGNORE INTO member_guild_roles (space_id, user_id, role_id)
                         VALUES (?1, ?2, ?3)",
                        params![event.space_id.0, target_hex, rid.0],
                    )?;
                }
            }
            EventPayload::MessagePinToggled { message_id, pinned } => {
                tx.execute(
                    "UPDATE messages SET pinned = ?1 WHERE message_id = ?2 AND space_id = ?3",
                    params![if *pinned { 1 } else { 0 }, message_id.0, event.space_id.0],
                )?;
            }
            EventPayload::SuperReactionAdded { message_id, emoji } => {
                tx.execute(
                    "INSERT INTO reactions (message_id, emoji, user_id, is_super)
                     VALUES (?1, ?2, ?3, 1)
                     ON CONFLICT(message_id, emoji, user_id) DO UPDATE SET is_super = 1",
                    params![message_id.0, emoji, author_hex],
                )?;
            }
            EventPayload::CustomEmojiUpserted { emoji } => {
                tx.execute(
                    "INSERT OR REPLACE INTO custom_emojis
                     (emoji_id, space_id, name, blob_hash, mime, animated, created_by, created_at_ms)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![
                        emoji.id.0,
                        event.space_id.0,
                        emoji.name,
                        emoji.blob_hash.0,
                        emoji.mime,
                        if emoji.animated { 1 } else { 0 },
                        emoji.created_by.to_hex(),
                        emoji.created_at_ms
                    ],
                )?;
            }
            EventPayload::CustomEmojiDeleted { emoji_id } => {
                tx.execute(
                    "DELETE FROM custom_emojis WHERE space_id = ?1 AND emoji_id = ?2",
                    params![event.space_id.0, emoji_id.0],
                )?;
            }
            EventPayload::CustomStickerUpserted { sticker } => {
                tx.execute(
                    "INSERT OR REPLACE INTO custom_stickers
                     (sticker_id, space_id, name, description, tags, blob_hash, mime, animated, created_by, created_at_ms)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                    params![
                        sticker.id.0,
                        event.space_id.0,
                        sticker.name,
                        sticker.description,
                        sticker.tags,
                        sticker.blob_hash.0,
                        sticker.mime,
                        if sticker.animated { 1 } else { 0 },
                        sticker.created_by.to_hex(),
                        sticker.created_at_ms
                    ],
                )?;
            }
            EventPayload::CustomStickerDeleted { sticker_id } => {
                tx.execute(
                    "DELETE FROM custom_stickers WHERE space_id = ?1 AND sticker_id = ?2",
                    params![event.space_id.0, sticker_id.0],
                )?;
            }
            EventPayload::SoundboardClipUpserted { clip } => {
                tx.execute(
                    "INSERT OR REPLACE INTO soundboard_clips
                     (clip_id, space_id, name, emoji, blob_hash, mime, duration_ms, volume_pct, created_by, created_at_ms)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                    params![
                        clip.id.0,
                        event.space_id.0,
                        clip.name,
                        clip.emoji,
                        clip.blob_hash.0,
                        clip.mime,
                        clip.duration_ms as i64,
                        clip.volume_pct as i64,
                        clip.created_by.to_hex(),
                        clip.created_at_ms
                    ],
                )?;
            }
            EventPayload::SoundboardClipDeleted { clip_id } => {
                tx.execute(
                    "DELETE FROM soundboard_clips WHERE space_id = ?1 AND clip_id = ?2",
                    params![event.space_id.0, clip_id.0],
                )?;
            }
            EventPayload::PollCreated { poll } => {
                let options_json = serde_json::to_string(&poll.options)
                    .map_err(|e| StorageError::Serialization(e.to_string()))?;
                tx.execute(
                    "INSERT OR REPLACE INTO polls
                     (poll_id, space_id, channel_id, message_id, question, options_json,
                      allow_multiselect, expires_at_ms, closed, created_at_ms)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                    params![
                        poll.id.0,
                        event.space_id.0,
                        poll.channel_id.0,
                        poll.message_id.0,
                        poll.question,
                        options_json,
                        if poll.allow_multiselect { 1 } else { 0 },
                        poll.expires_at_ms,
                        if poll.closed { 1 } else { 0 },
                        poll.created_at_ms
                    ],
                )?;
                tx.execute(
                    "UPDATE messages SET poll_id = ?1 WHERE message_id = ?2 AND space_id = ?3",
                    params![poll.id.0, poll.message_id.0, event.space_id.0],
                )?;
            }
            EventPayload::PollVoteSet {
                poll_id,
                option_indices,
            } => {
                tx.execute(
                    "DELETE FROM poll_votes WHERE poll_id = ?1 AND user_id = ?2",
                    params![poll_id.0, author_hex],
                )?;
                for idx in option_indices {
                    tx.execute(
                        "INSERT OR IGNORE INTO poll_votes (poll_id, user_id, option_index)
                         VALUES (?1, ?2, ?3)",
                        params![poll_id.0, author_hex, *idx as i64],
                    )?;
                }
            }
            EventPayload::ServerFolderUpserted { folder } => {
                let space_ids_json = serde_json::to_string(&folder.space_ids)
                    .map_err(|e| StorageError::Serialization(e.to_string()))?;
                tx.execute(
                    "INSERT OR REPLACE INTO server_folders
                     (folder_id, name, color_rgb, position, space_ids_json)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        folder.id.0,
                        folder.name,
                        folder.color_rgb as i64,
                        folder.position,
                        space_ids_json
                    ],
                )?;
            }
            EventPayload::ServerFolderDeleted { folder_id } => {
                tx.execute(
                    "DELETE FROM server_folders WHERE folder_id = ?1",
                    params![folder_id.0],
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
                avatar_decoration, profile_effect, display_name_style, profile_frame,
                typing_style, custom_typing_text, updated_at_ms
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21)",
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
                profile.avatar_decoration,
                profile.profile_effect,
                profile.display_name_style,
                profile.profile_frame,
                profile.typing_style,
                profile.custom_typing_text,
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
             (space_id, name, description, owner_id, is_dm, is_group_dm, dm_peer_id, current_epoch, created_at_ms)
             VALUES (?1, ?2, '', ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                space_id.0,
                name,
                owner_id.to_hex(),
                if is_dm { 1 } else { 0 },
                if space_id.is_group_dm() { 1 } else { 0 },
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
            "SELECT space_id, name, description, icon_blob, banner_blob, splash_blob, vanity_slug,
                    owner_id, is_dm, is_group_dm, dm_peer_id, current_epoch, created_at_ms
             FROM spaces ORDER BY is_dm ASC, created_at_ms ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, Option<String>>(5)?,
                r.get::<_, Option<String>>(6)?,
                r.get::<_, String>(7)?,
                r.get::<_, i64>(8)? != 0,
                r.get::<_, i64>(9)? != 0,
                r.get::<_, Option<String>>(10)?,
                r.get::<_, i64>(11)? as u32,
                r.get::<_, i64>(12)?,
            ))
        })?;

        let mut spaces = Vec::new();
        for row in rows {
            let (
                id,
                name,
                description,
                icon_blob,
                banner_blob,
                splash_blob,
                vanity_slug,
                owner_hex,
                is_dm,
                is_group_dm,
                dm_peer_hex,
                current_epoch,
                created_at_ms,
            ) = row?;
            if let Ok(owner_id) = UserId::from_hex(&owner_hex) {
                let dm_peer_id = dm_peer_hex.and_then(|h| UserId::from_hex(&h).ok());
                spaces.push(Space {
                    id: SpaceId(id),
                    name,
                    description,
                    icon_blob: icon_blob.map(BlobHash),
                    banner_blob: banner_blob.map(BlobHash),
                    splash_blob: splash_blob.map(BlobHash),
                    vanity_slug,
                    owner_id,
                    is_dm,
                    is_group_dm,
                    dm_peer_id,
                    current_epoch,
                    created_at_ms,
                });
            }
        }
        Ok(spaces)
    }

    pub fn get_space(&self, space_id: &SpaceId) -> StorageResult<Option<Space>> {
        let conn = self.conn.lock().unwrap();
        let row = conn
            .query_row(
                "SELECT space_id, name, description, icon_blob, banner_blob, splash_blob, vanity_slug,
                        owner_id, is_dm, is_group_dm, dm_peer_id, current_epoch, created_at_ms
                 FROM spaces WHERE space_id = ?1",
                params![space_id.0],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, Option<String>>(3)?,
                        r.get::<_, Option<String>>(4)?,
                        r.get::<_, Option<String>>(5)?,
                        r.get::<_, Option<String>>(6)?,
                        r.get::<_, String>(7)?,
                        r.get::<_, i64>(8)? != 0,
                        r.get::<_, i64>(9)? != 0,
                        r.get::<_, Option<String>>(10)?,
                        r.get::<_, i64>(11)? as u32,
                        r.get::<_, i64>(12)?,
                    ))
                },
            )
            .optional()?;
        Ok(row.and_then(
            |(
                id,
                name,
                description,
                icon_blob,
                banner_blob,
                splash_blob,
                vanity_slug,
                owner_hex,
                is_dm,
                is_group_dm,
                dm_peer_hex,
                current_epoch,
                created_at_ms,
            )| {
                let owner_id = UserId::from_hex(&owner_hex).ok()?;
                let dm_peer_id = dm_peer_hex.and_then(|h| UserId::from_hex(&h).ok());
                Some(Space {
                    id: SpaceId(id),
                    name,
                    description,
                    icon_blob: icon_blob.map(BlobHash),
                    banner_blob: banner_blob.map(BlobHash),
                    splash_blob: splash_blob.map(BlobHash),
                    vanity_slug,
                    owner_id,
                    is_dm,
                    is_group_dm,
                    dm_peer_id,
                    current_epoch,
                    created_at_ms,
                })
            },
        ))
    }

    pub fn get_member(&self, space_id: &SpaceId, user_id: UserId) -> StorageResult<Option<Member>> {
        let user_hex = user_id.to_hex();
        let conn = self.conn.lock().unwrap();
        let row = conn
            .query_row(
                "SELECT space_id, user_id, role, nickname, space_avatar_blob, space_banner_blob,
                        space_bio, space_avatar_decoration, space_profile_frame,
                        x25519_public, endpoint_hint, joined_at_ms
                 FROM members WHERE space_id = ?1 AND user_id = ?2 AND kicked = 0",
                params![space_id.0, user_hex],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, i32>(2)?,
                        r.get::<_, Option<String>>(3)?,
                        r.get::<_, Option<String>>(4)?,
                        r.get::<_, Option<String>>(5)?,
                        r.get::<_, Option<String>>(6)?,
                        r.get::<_, Option<String>>(7)?,
                        r.get::<_, Option<String>>(8)?,
                        r.get::<_, Option<Vec<u8>>>(9)?,
                        r.get::<_, Option<String>>(10)?,
                        r.get::<_, i64>(11)?,
                    ))
                },
            )
            .optional()?;
        let Some((
            sp,
            uid_hex,
            role_int,
            nickname,
            space_avatar_blob,
            space_banner_blob,
            space_bio,
            space_avatar_decoration,
            space_profile_frame,
            x25519_bytes,
            endpoint_hint,
            joined_at_ms,
        )) = row
        else {
            return Ok(None);
        };
        let mut rstmt = conn.prepare(
            "SELECT role_id FROM member_guild_roles WHERE space_id = ?1 AND user_id = ?2",
        )?;
        let custom_role_ids: Vec<RoleId> = rstmt
            .query_map(params![space_id.0, uid_hex], |r| Ok(RoleId(r.get(0)?)))?
            .filter_map(Result::ok)
            .collect();
        let role = match role_int {
            2 => Role::Owner,
            1 => Role::Admin,
            _ => Role::Member,
        };
        Ok(Some(Member {
            space_id: SpaceId(sp),
            user_id,
            role,
            nickname,
            space_avatar_blob: space_avatar_blob.map(BlobHash),
            space_banner_blob: space_banner_blob.map(BlobHash),
            space_bio,
            space_avatar_decoration,
            space_profile_frame,
            custom_role_ids,
            x25519_public: x25519_bytes.and_then(|b| b.try_into().ok()),
            endpoint_hint,
            joined_at_ms,
        }))
    }

    pub fn is_member_kicked(&self, space_id: &SpaceId, user_id: UserId) -> StorageResult<bool> {
        let conn = self.conn.lock().unwrap();
        let kicked: Option<i64> = conn
            .query_row(
                "SELECT kicked FROM members WHERE space_id = ?1 AND user_id = ?2",
                params![space_id.0, user_id.to_hex()],
                |r| r.get(0),
            )
            .optional()?;
        Ok(kicked == Some(1))
    }

    pub fn get_message(&self, message_id: &MessageId) -> StorageResult<Option<ChatMessage>> {
        let conn = self.conn.lock().unwrap();
        let row = conn
            .query_row(
                "SELECT message_id, space_id, channel_id, author_id, content, reply_to,
                        attachments_json, created_at_ms, edited_at_ms, deleted,
                        pinned, thread_id, poll_id
                 FROM messages WHERE message_id = ?1",
                params![message_id.0],
                |r| {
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
                        r.get::<_, i64>(10)? != 0,
                        r.get::<_, Option<String>>(11)?,
                        r.get::<_, Option<String>>(12)?,
                    ))
                },
            )
            .optional()?;
        let Some((
            id,
            sp,
            ch,
            author_hex,
            content,
            reply_to,
            att_json,
            created_at_ms,
            edited_at_ms,
            deleted,
            pinned,
            thread_id,
            poll_id,
        )) = row
        else {
            return Ok(None);
        };
        let Ok(author_id) = UserId::from_hex(&author_hex) else {
            return Ok(None);
        };
        let attachments: Vec<AttachmentRef> =
            serde_json::from_str(&att_json).unwrap_or_default();
        let (reactions, super_reactions) = Self::load_reactions_locked(&conn, &id)?;
        Ok(Some(ChatMessage {
            id: MessageId(id),
            space_id: SpaceId(sp),
            channel_id: ChannelId(ch),
            author_id,
            content,
            reply_to: reply_to.map(MessageId),
            attachments,
            reactions,
            super_reactions,
            pinned,
            thread_id: thread_id.map(ChannelId),
            poll_id: poll_id.map(PollId),
            created_at_ms,
            edited_at_ms,
            deleted,
        }))
    }

    pub fn list_channels(&self, space_id: &SpaceId) -> StorageResult<Vec<Channel>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT channel_id, space_id, name, topic, kind, position,
                    category_id, parent_channel_id, bitrate_kbps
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
            let category_id: Option<String> = r.get(6)?;
            let parent_channel_id: Option<String> = r.get(7)?;
            let bitrate_kbps: i64 = r.get(8)?;
            Ok(Channel {
                id: ChannelId(id),
                space_id: SpaceId(sp),
                name,
                topic,
                kind: ChannelKind::from_str_lossy(&kind_str),
                position,
                category_id: category_id.map(ChannelId),
                parent_channel_id: parent_channel_id.map(ChannelId),
                bitrate_kbps: bitrate_kbps.max(8) as u32,
            })
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn list_members(&self, space_id: &SpaceId) -> StorageResult<Vec<Member>> {
        let conn = self.conn.lock().unwrap();
        let mut role_stmt = conn.prepare(
            "SELECT user_id, role_id FROM member_guild_roles WHERE space_id = ?1",
        )?;
        let mut role_map: BTreeMap<String, Vec<RoleId>> = BTreeMap::new();
        for row in role_stmt.query_map(params![space_id.0], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })? {
            let (uid, rid) = row?;
            role_map.entry(uid).or_default().push(RoleId(rid));
        }
        drop(role_stmt);

        let mut stmt = conn.prepare(
            "SELECT space_id, user_id, role, nickname, space_avatar_blob, space_banner_blob,
                    space_bio, space_avatar_decoration, space_profile_frame,
                    x25519_public, endpoint_hint, joined_at_ms
             FROM members WHERE space_id = ?1 AND kicked = 0
             ORDER BY role DESC, joined_at_ms ASC",
        )?;
        let rows = stmt.query_map(params![space_id.0], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i32>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, Option<String>>(5)?,
                r.get::<_, Option<String>>(6)?,
                r.get::<_, Option<String>>(7)?,
                r.get::<_, Option<String>>(8)?,
                r.get::<_, Option<Vec<u8>>>(9)?,
                r.get::<_, Option<String>>(10)?,
                r.get::<_, i64>(11)?,
            ))
        })?;

        let mut members = Vec::new();
        for row in rows {
            let (
                sp,
                user_hex,
                role_int,
                nickname,
                space_avatar_blob,
                space_banner_blob,
                space_bio,
                space_avatar_decoration,
                space_profile_frame,
                x25519_bytes,
                endpoint_hint,
                joined_at_ms,
            ) = row?;
            if let Ok(user_id) = UserId::from_hex(&user_hex) {
                let role = match role_int {
                    2 => Role::Owner,
                    1 => Role::Admin,
                    _ => Role::Member,
                };
                let x25519_public = x25519_bytes.and_then(|b| b.try_into().ok());
                let custom_role_ids = role_map.remove(&user_hex).unwrap_or_default();
                members.push(Member {
                    space_id: SpaceId(sp),
                    user_id,
                    role,
                    nickname,
                    space_avatar_blob: space_avatar_blob.map(BlobHash),
                    space_banner_blob: space_banner_blob.map(BlobHash),
                    space_bio,
                    space_avatar_decoration,
                    space_profile_frame,
                    custom_role_ids,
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
            "SELECT message_id, space_id, channel_id, author_id, content, reply_to,
                    attachments_json, created_at_ms, edited_at_ms, deleted,
                    pinned, thread_id, poll_id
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
                r.get::<_, i64>(10)? != 0,
                r.get::<_, Option<String>>(11)?,
                r.get::<_, Option<String>>(12)?,
            ))
        })?;

        let mut messages = Vec::new();
        for row in rows {
            let (
                id,
                sp,
                ch,
                author_hex,
                content,
                reply_to,
                att_json,
                created_at_ms,
                edited_at_ms,
                deleted,
                pinned,
                thread_id,
                poll_id,
            ) = row?;
            if let Ok(author_id) = UserId::from_hex(&author_hex) {
                let attachments: Vec<AttachmentRef> =
                    serde_json::from_str(&att_json).unwrap_or_default();
                let (reactions, super_reactions) = Self::load_reactions_locked(&conn, &id)?;
                messages.push(ChatMessage {
                    id: MessageId(id),
                    space_id: SpaceId(sp),
                    channel_id: ChannelId(ch),
                    author_id,
                    content,
                    reply_to: reply_to.map(MessageId),
                    attachments,
                    reactions,
                    super_reactions,
                    pinned,
                    thread_id: thread_id.map(ChannelId),
                    poll_id: poll_id.map(PollId),
                    created_at_ms,
                    edited_at_ms,
                    deleted,
                });
            }
        }
        Ok(messages)
    }

    pub fn list_pinned_messages(
        &self,
        channel_id: &ChannelId,
    ) -> StorageResult<Vec<ChatMessage>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT message_id, space_id, channel_id, author_id, content, reply_to,
                    attachments_json, created_at_ms, edited_at_ms, deleted,
                    pinned, thread_id, poll_id
             FROM messages
             WHERE channel_id = ?1 AND deleted = 0 AND pinned = 1
             ORDER BY created_at_ms DESC",
        )?;
        let rows = stmt.query_map(params![channel_id.0], |r| {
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
                r.get::<_, i64>(10)? != 0,
                r.get::<_, Option<String>>(11)?,
                r.get::<_, Option<String>>(12)?,
            ))
        })?;

        let mut messages = Vec::new();
        for row in rows {
            let (
                id,
                sp,
                ch,
                author_hex,
                content,
                reply_to,
                att_json,
                created_at_ms,
                edited_at_ms,
                deleted,
                pinned,
                thread_id,
                poll_id,
            ) = row?;
            if let Ok(author_id) = UserId::from_hex(&author_hex) {
                let attachments: Vec<AttachmentRef> =
                    serde_json::from_str(&att_json).unwrap_or_default();
                let (reactions, super_reactions) = Self::load_reactions_locked(&conn, &id)?;
                messages.push(ChatMessage {
                    id: MessageId(id),
                    space_id: SpaceId(sp),
                    channel_id: ChannelId(ch),
                    author_id,
                    content,
                    reply_to: reply_to.map(MessageId),
                    attachments,
                    reactions,
                    super_reactions,
                    pinned,
                    thread_id: thread_id.map(ChannelId),
                    poll_id: poll_id.map(PollId),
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
    ) -> StorageResult<(
        BTreeMap<String, Vec<UserId>>,
        BTreeMap<String, Vec<UserId>>,
    )> {
        let mut stmt = conn.prepare(
            "SELECT emoji, user_id, is_super FROM reactions WHERE message_id = ?1 ORDER BY emoji ASC",
        )?;
        let rows = stmt.query_map(params![message_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)? != 0,
            ))
        })?;
        let mut normal: BTreeMap<String, Vec<UserId>> = BTreeMap::new();
        let mut super_rx: BTreeMap<String, Vec<UserId>> = BTreeMap::new();
        for row in rows {
            let (emoji, user_hex, is_super) = row?;
            if let Ok(uid) = UserId::from_hex(&user_hex) {
                if is_super {
                    super_rx.entry(emoji).or_default().push(uid);
                } else {
                    normal.entry(emoji).or_default().push(uid);
                }
            }
        }
        Ok((normal, super_rx))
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
                    m.attachments_json, m.created_at_ms, m.edited_at_ms, m.deleted,
                    m.pinned, m.thread_id, m.poll_id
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
                r.get::<_, i64>(10)? != 0,
                r.get::<_, Option<String>>(11)?,
                r.get::<_, Option<String>>(12)?,
            ))
        })?;

        let mut results = Vec::new();
        for row in rows {
            let (
                id,
                sp,
                ch,
                author_hex,
                content,
                reply_to,
                att_json,
                created_at_ms,
                edited_at_ms,
                deleted,
                pinned,
                thread_id,
                poll_id,
            ) = row?;
            if let Ok(author_id) = UserId::from_hex(&author_hex) {
                let attachments: Vec<AttachmentRef> =
                    serde_json::from_str(&att_json).unwrap_or_default();
                let (reactions, super_reactions) = Self::load_reactions_locked(&conn, &id)?;
                results.push(ChatMessage {
                    id: MessageId(id),
                    space_id: SpaceId(sp),
                    channel_id: ChannelId(ch),
                    author_id,
                    content,
                    reply_to: reply_to.map(MessageId),
                    attachments,
                    reactions,
                    super_reactions,
                    pinned,
                    thread_id: thread_id.map(ChannelId),
                    poll_id: poll_id.map(PollId),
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
                    custom_status_text, custom_status_emoji, avatar_decoration, profile_effect,
                    display_name_style, profile_frame, typing_style, custom_typing_text,
                    updated_at_ms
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
                r.get::<_, Option<String>>(14)?,
                r.get::<_, Option<String>>(15)?,
                r.get::<_, Option<String>>(16)?,
                r.get::<_, Option<String>>(17)?,
                r.get::<_, Option<String>>(18)?,
                r.get::<_, Option<String>>(19)?,
                r.get::<_, i64>(20)?,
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
                avatar_decoration,
                profile_effect,
                display_name_style,
                profile_frame,
                typing_style,
                custom_typing_text,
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
                        avatar_decoration,
                        profile_effect,
                        display_name_style,
                        profile_frame,
                        typing_style,
                        custom_typing_text,
                        updated_at_ms,
                    },
                );
            }
        }
        Ok(map)
    }

    pub fn delete_space_local(&self, space_id: &SpaceId) -> StorageResult<()> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM poll_votes WHERE poll_id IN (SELECT poll_id FROM polls WHERE space_id = ?1)", params![space_id.0])?;
        tx.execute("DELETE FROM polls WHERE space_id = ?1", params![space_id.0])?;
        tx.execute("DELETE FROM custom_emojis WHERE space_id = ?1", params![space_id.0])?;
        tx.execute("DELETE FROM custom_stickers WHERE space_id = ?1", params![space_id.0])?;
        tx.execute("DELETE FROM soundboard_clips WHERE space_id = ?1", params![space_id.0])?;
        tx.execute("DELETE FROM member_guild_roles WHERE space_id = ?1", params![space_id.0])?;
        tx.execute("DELETE FROM guild_roles WHERE space_id = ?1", params![space_id.0])?;
        tx.execute("DELETE FROM reactions WHERE message_id IN (SELECT message_id FROM messages WHERE space_id = ?1)", params![space_id.0])?;
        tx.execute("DELETE FROM messages_fts WHERE space_id = ?1", params![space_id.0])?;
        tx.execute("DELETE FROM messages WHERE space_id = ?1", params![space_id.0])?;
        tx.execute("DELETE FROM channels WHERE space_id = ?1", params![space_id.0])?;
        tx.execute("DELETE FROM members WHERE space_id = ?1", params![space_id.0])?;
        tx.execute("DELETE FROM space_keys WHERE space_id = ?1", params![space_id.0])?;
        tx.execute("DELETE FROM peer_hints WHERE space_id = ?1", params![space_id.0])?;
        tx.execute("DELETE FROM events WHERE space_id = ?1", params![space_id.0])?;
        tx.execute("DELETE FROM spaces WHERE space_id = ?1", params![space_id.0])?;
        tx.commit()?;
        Ok(())
    }

    /// Return every known unique peer member across all Spaces/DMs (excluding `exclude_user`).
    pub fn list_known_contacts(&self, exclude_user: UserId) -> StorageResult<Vec<Member>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT space_id, user_id, role, nickname, space_avatar_blob, space_banner_blob,
                    space_bio, space_avatar_decoration, space_profile_frame,
                    x25519_public, endpoint_hint, joined_at_ms
             FROM members WHERE kicked = 0 AND user_id != ?1
             ORDER BY (x25519_public IS NOT NULL) DESC, (endpoint_hint IS NOT NULL) DESC, joined_at_ms DESC",
        )?;
        let rows = stmt.query_map(params![exclude_user.to_hex()], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i32>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, Option<String>>(5)?,
                r.get::<_, Option<String>>(6)?,
                r.get::<_, Option<String>>(7)?,
                r.get::<_, Option<String>>(8)?,
                r.get::<_, Option<Vec<u8>>>(9)?,
                r.get::<_, Option<String>>(10)?,
                r.get::<_, i64>(11)?,
            ))
        })?;
        let mut index_by_uid: std::collections::HashMap<UserId, usize> =
            std::collections::HashMap::new();
        let mut out: Vec<Member> = Vec::new();
        for row in rows {
            let (
                sp,
                user_hex,
                role_int,
                nickname,
                space_avatar_blob,
                space_banner_blob,
                space_bio,
                space_avatar_decoration,
                space_profile_frame,
                x25519_bytes,
                endpoint_hint,
                joined_at_ms,
            ) = row?;
            if let Ok(uid) = UserId::from_hex(&user_hex) {
                let parsed_pk = x25519_bytes.and_then(|b| b.try_into().ok());
                if let Some(&idx) = index_by_uid.get(&uid) {
                    if out[idx].x25519_public.is_none() && parsed_pk.is_some() {
                        out[idx].x25519_public = parsed_pk;
                    }
                    if out[idx].endpoint_hint.is_none() && endpoint_hint.is_some() {
                        out[idx].endpoint_hint = endpoint_hint;
                    }
                    continue;
                }
                let role = match role_int {
                    2 => Role::Owner,
                    1 => Role::Admin,
                    _ => Role::Member,
                };
                index_by_uid.insert(uid, out.len());
                out.push(Member {
                    space_id: SpaceId(sp),
                    user_id: uid,
                    role,
                    nickname,
                    space_avatar_blob: space_avatar_blob.map(BlobHash),
                    space_banner_blob: space_banner_blob.map(BlobHash),
                    space_bio,
                    space_avatar_decoration,
                    space_profile_frame,
                    custom_role_ids: Vec::new(),
                    x25519_public: parsed_pk,
                    endpoint_hint,
                    joined_at_ms,
                });
            }
        }
        Ok(out)
    }

    pub fn list_guild_roles(&self, space_id: &SpaceId) -> StorageResult<Vec<GuildRole>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT role_id, space_id, name, color_rgb, hoisted, position, permissions, mentionable
             FROM guild_roles WHERE space_id = ?1 ORDER BY position DESC, name ASC",
        )?;
        let rows = stmt.query_map(params![space_id.0], |r| {
            Ok(GuildRole {
                id: RoleId(r.get(0)?),
                space_id: SpaceId(r.get(1)?),
                name: r.get(2)?,
                color_rgb: r.get::<_, i64>(3)? as u32,
                hoisted: r.get::<_, i64>(4)? != 0,
                position: r.get(5)?,
                permissions: r.get::<_, i64>(6)? as u64,
                mentionable: r.get::<_, i64>(7)? != 0,
            })
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn list_server_folders(&self) -> StorageResult<Vec<ServerFolder>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT folder_id, name, color_rgb, position, space_ids_json
             FROM server_folders ORDER BY position ASC, name ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            let space_ids_json: String = r.get(4)?;
            let space_ids: Vec<SpaceId> =
                serde_json::from_str(&space_ids_json).unwrap_or_default();
            Ok(ServerFolder {
                id: FolderId(r.get(0)?),
                name: r.get(1)?,
                color_rgb: r.get::<_, i64>(2)? as u32,
                position: r.get(3)?,
                space_ids,
            })
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    /// List custom emojis for a specific guild, or globally across all joined guilds when `space_id` is `None`.
    pub fn list_custom_emojis(
        &self,
        space_id: Option<&SpaceId>,
    ) -> StorageResult<Vec<CustomEmoji>> {
        let conn = self.conn.lock().unwrap();
        let mut out = Vec::new();
        let map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<(String, String, String, String, String, bool, String, i64)> {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get::<_, i64>(5)? != 0,
                r.get(6)?,
                r.get(7)?,
            ))
        };
        let rows: Vec<_> = if let Some(sp) = space_id {
            let mut stmt = conn.prepare(
                "SELECT emoji_id, space_id, name, blob_hash, mime, animated, created_by, created_at_ms
                 FROM custom_emojis WHERE space_id = ?1 ORDER BY name ASC",
            )?;
            let collected = stmt
                .query_map(params![sp.0], map_row)?
                .filter_map(Result::ok)
                .collect();
            collected
        } else {
            let mut stmt = conn.prepare(
                "SELECT emoji_id, space_id, name, blob_hash, mime, animated, created_by, created_at_ms
                 FROM custom_emojis ORDER BY name ASC",
            )?;
            let collected = stmt
                .query_map([], map_row)?
                .filter_map(Result::ok)
                .collect();
            collected
        };
        for (id, sp, name, blob_hash, mime, animated, created_by_hex, created_at_ms) in rows {
            if let Ok(created_by) = UserId::from_hex(&created_by_hex) {
                out.push(CustomEmoji {
                    id: EmojiId(id),
                    space_id: SpaceId(sp),
                    name,
                    blob_hash: BlobHash(blob_hash),
                    mime,
                    animated,
                    created_by,
                    created_at_ms,
                });
            }
        }
        Ok(out)
    }

    /// List custom stickers for a specific guild, or globally across all joined guilds when `space_id` is `None`.
    pub fn list_custom_stickers(
        &self,
        space_id: Option<&SpaceId>,
    ) -> StorageResult<Vec<CustomSticker>> {
        let conn = self.conn.lock().unwrap();
        let mut out = Vec::new();
        let map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<(String, String, String, String, String, String, String, bool, String, i64)> {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get::<_, i64>(7)? != 0,
                r.get(8)?,
                r.get(9)?,
            ))
        };
        let rows: Vec<_> = if let Some(sp) = space_id {
            let mut stmt = conn.prepare(
                "SELECT sticker_id, space_id, name, description, tags, blob_hash, mime, animated, created_by, created_at_ms
                 FROM custom_stickers WHERE space_id = ?1 ORDER BY name ASC",
            )?;
            let collected = stmt
                .query_map(params![sp.0], map_row)?
                .filter_map(Result::ok)
                .collect();
            collected
        } else {
            let mut stmt = conn.prepare(
                "SELECT sticker_id, space_id, name, description, tags, blob_hash, mime, animated, created_by, created_at_ms
                 FROM custom_stickers ORDER BY name ASC",
            )?;
            let collected = stmt
                .query_map([], map_row)?
                .filter_map(Result::ok)
                .collect();
            collected
        };
        for (
            id,
            sp,
            name,
            description,
            tags,
            blob_hash,
            mime,
            animated,
            created_by_hex,
            created_at_ms,
        ) in rows
        {
            if let Ok(created_by) = UserId::from_hex(&created_by_hex) {
                out.push(CustomSticker {
                    id: StickerId(id),
                    space_id: SpaceId(sp),
                    name,
                    description,
                    tags,
                    blob_hash: BlobHash(blob_hash),
                    mime,
                    animated,
                    created_by,
                    created_at_ms,
                });
            }
        }
        Ok(out)
    }

    pub fn list_soundboard_clips(&self, space_id: &SpaceId) -> StorageResult<Vec<SoundboardClip>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT clip_id, space_id, name, emoji, blob_hash, mime, duration_ms, volume_pct, created_by, created_at_ms
             FROM soundboard_clips WHERE space_id = ?1 ORDER BY name ASC",
        )?;
        let rows = stmt.query_map(params![space_id.0], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, i64>(6)? as u32,
                r.get::<_, i64>(7)? as u16,
                r.get::<_, String>(8)?,
                r.get::<_, i64>(9)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (id, sp, name, emoji, blob_hash, mime, duration_ms, volume_pct, created_by_hex, created_at_ms) = row?;
            if let Ok(created_by) = UserId::from_hex(&created_by_hex) {
                out.push(SoundboardClip {
                    id: SoundboardClipId(id),
                    space_id: SpaceId(sp),
                    name,
                    emoji,
                    blob_hash: BlobHash(blob_hash),
                    mime,
                    duration_ms,
                    volume_pct,
                    created_by,
                    created_at_ms,
                });
            }
        }
        Ok(out)
    }

    pub fn list_all_soundboard_clips(&self) -> StorageResult<Vec<SoundboardClip>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT clip_id, space_id, name, emoji, blob_hash, mime, duration_ms, volume_pct, created_by, created_at_ms
             FROM soundboard_clips ORDER BY name ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, i64>(6)? as u32,
                r.get::<_, i64>(7)? as u16,
                r.get::<_, String>(8)?,
                r.get::<_, i64>(9)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (id, sp, name, emoji, blob_hash, mime, duration_ms, volume_pct, created_by_hex, created_at_ms) = row?;
            if let Ok(created_by) = UserId::from_hex(&created_by_hex) {
                out.push(SoundboardClip {
                    id: SoundboardClipId(id),
                    space_id: SpaceId(sp),
                    name,
                    emoji,
                    blob_hash: BlobHash(blob_hash),
                    mime,
                    duration_ms,
                    volume_pct,
                    created_by,
                    created_at_ms,
                });
            }
        }
        Ok(out)
    }

    pub fn list_polls(&self, channel_id: &ChannelId) -> StorageResult<Vec<Poll>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT poll_id, space_id, channel_id, message_id, question, options_json,
                    allow_multiselect, expires_at_ms, closed, created_at_ms
             FROM polls WHERE channel_id = ?1 ORDER BY created_at_ms ASC",
        )?;
        let raw_polls: Vec<_> = stmt
            .query_map(params![channel_id.0], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, i64>(6)? != 0,
                    r.get::<_, Option<i64>>(7)?,
                    r.get::<_, i64>(8)? != 0,
                    r.get::<_, i64>(9)?,
                ))
            })?
            .filter_map(Result::ok)
            .collect();
        drop(stmt);

        let mut out = Vec::new();
        for (
            poll_id,
            space_id,
            ch_id,
            message_id,
            question,
            options_json,
            allow_multiselect,
            expires_at_ms,
            closed,
            created_at_ms,
        ) in raw_polls
        {
            let options: Vec<PollOption> = serde_json::from_str(&options_json).unwrap_or_default();
            let mut vstmt = conn.prepare(
                "SELECT option_index, user_id FROM poll_votes WHERE poll_id = ?1 ORDER BY option_index ASC",
            )?;
            let mut votes: BTreeMap<usize, Vec<UserId>> = BTreeMap::new();
            for vrow in vstmt.query_map(params![poll_id], |r| {
                Ok((r.get::<_, i64>(0)? as usize, r.get::<_, String>(1)?))
            })? {
                let (idx, user_hex) = vrow?;
                if let Ok(uid) = UserId::from_hex(&user_hex) {
                    votes.entry(idx).or_default().push(uid);
                }
            }
            out.push(Poll {
                id: PollId(poll_id),
                space_id: SpaceId(space_id),
                channel_id: ChannelId(ch_id),
                message_id: MessageId(message_id),
                question,
                options,
                allow_multiselect,
                expires_at_ms,
                closed,
                created_at_ms,
                votes,
            });
        }
        Ok(out)
    }

    pub fn upsert_blob_transfer(
        &self,
        record: &BlobTransferRecord,
        bitmap: &[u8],
    ) -> StorageResult<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR REPLACE INTO blob_transfers
             (blob_hash, space_id, filename, total_bytes, chunk_size, total_chunks,
              completed_chunks, bitmap, state, updated_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                record.blob_hash.0,
                record.space_id.as_ref().map(|s| &s.0),
                record.filename,
                record.total_bytes as i64,
                record.chunk_size as i64,
                record.total_chunks as i64,
                record.completed_chunks as i64,
                bitmap,
                record.state.as_str(),
                record.updated_at_ms
            ],
        )?;
        Ok(())
    }

    pub fn get_blob_transfer(
        &self,
        hash: &BlobHash,
    ) -> StorageResult<Option<(BlobTransferRecord, Vec<u8>)>> {
        let conn = self.conn.lock().unwrap();
        let row = conn
            .query_row(
                "SELECT blob_hash, space_id, filename, total_bytes, chunk_size, total_chunks,
                        completed_chunks, bitmap, state, updated_at_ms
                 FROM blob_transfers WHERE blob_hash = ?1",
                params![hash.0],
                |r| {
                    let state_str: String = r.get(8)?;
                    Ok((
                        BlobTransferRecord {
                            blob_hash: BlobHash(r.get(0)?),
                            space_id: r.get::<_, Option<String>>(1)?.map(SpaceId),
                            filename: r.get(2)?,
                            total_bytes: r.get::<_, i64>(3)? as u64,
                            chunk_size: r.get::<_, i64>(4)? as u32,
                            total_chunks: r.get::<_, i64>(5)? as u32,
                            completed_chunks: r.get::<_, i64>(6)? as u32,
                            state: BlobTransferState::from_str_lossy(&state_str),
                            updated_at_ms: r.get(9)?,
                        },
                        r.get::<_, Vec<u8>>(7)?,
                    ))
                },
            )
            .optional()?;
        Ok(row)
    }

    pub fn list_active_blob_transfers(&self) -> StorageResult<Vec<BlobTransferRecord>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT blob_hash, space_id, filename, total_bytes, chunk_size, total_chunks,
                    completed_chunks, state, updated_at_ms
             FROM blob_transfers
             WHERE state != 'completed'
             ORDER BY updated_at_ms DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            let state_str: String = r.get(7)?;
            Ok(BlobTransferRecord {
                blob_hash: BlobHash(r.get(0)?),
                space_id: r.get::<_, Option<String>>(1)?.map(SpaceId),
                filename: r.get(2)?,
                total_bytes: r.get::<_, i64>(3)? as u64,
                chunk_size: r.get::<_, i64>(4)? as u32,
                total_chunks: r.get::<_, i64>(5)? as u32,
                completed_chunks: r.get::<_, i64>(6)? as u32,
                state: BlobTransferState::from_str_lossy(&state_str),
                updated_at_ms: r.get(8)?,
            })
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn delete_blob_transfer(&self, hash: &BlobHash) -> StorageResult<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM blob_transfers WHERE blob_hash = ?1",
            params![hash.0],
        )?;
        Ok(())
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

    #[test]
    fn storage_v2_migration_preserves_v1_data_and_streams_large_blob_chunks() {
        use crate::blobs::{chunk_count, BlobStore, DEFAULT_CHUNK_SIZE};
        use chudcord_core::model::permissions;
        use std::fs;

        let temp_root = std::env::temp_dir().join(format!(
            "chudcord-phase1-test-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        fs::create_dir_all(&temp_root).unwrap();
        let db_path = temp_root.join("v1.db");

        // 1. Seed an exact v1 SQLite database (user_version = 0)
        let alice = LocalIdentity::generate("AliceV1");
        let bob = LocalIdentity::generate("BobV1");
        let v1_space_id = SpaceId("v1-space".into());
        let v1_ch_id = ChannelId("v1-ch".into());
        let v1_msg_id = MessageId("v1-msg".into());
        {
            let conn = Connection::open(&db_path).unwrap();
            conn.execute_batch(
                r#"
                CREATE TABLE events (
                    event_id TEXT PRIMARY KEY,
                    space_id TEXT NOT NULL,
                    hlc_ms INTEGER NOT NULL,
                    hlc_logical INTEGER NOT NULL,
                    author_id TEXT NOT NULL,
                    raw_json TEXT NOT NULL
                );
                CREATE TABLE spaces (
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
                CREATE TABLE space_keys (
                    space_id TEXT NOT NULL,
                    epoch INTEGER NOT NULL,
                    key_bytes BLOB NOT NULL,
                    PRIMARY KEY (space_id, epoch)
                );
                CREATE TABLE channels (
                    channel_id TEXT PRIMARY KEY,
                    space_id TEXT NOT NULL,
                    name TEXT NOT NULL,
                    topic TEXT NOT NULL,
                    kind TEXT NOT NULL,
                    position INTEGER NOT NULL DEFAULT 0,
                    deleted INTEGER NOT NULL DEFAULT 0
                );
                CREATE TABLE members (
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
                CREATE TABLE messages (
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
                CREATE VIRTUAL TABLE messages_fts USING fts5(
                    message_id UNINDEXED,
                    space_id UNINDEXED,
                    channel_id UNINDEXED,
                    content
                );
                CREATE TABLE reactions (
                    message_id TEXT NOT NULL,
                    emoji TEXT NOT NULL,
                    user_id TEXT NOT NULL,
                    PRIMARY KEY (message_id, emoji, user_id)
                );
                CREATE TABLE profiles (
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
                CREATE TABLE peer_hints (
                    space_id TEXT NOT NULL,
                    endpoint_id TEXT NOT NULL,
                    relay_url TEXT,
                    direct_addrs_json TEXT NOT NULL,
                    last_seen_ms INTEGER NOT NULL,
                    PRIMARY KEY (space_id, endpoint_id)
                );
                "#,
            )
            .unwrap();
            conn.execute(
                "INSERT INTO spaces VALUES (?1, 'Legacy Guild', 'Preserved', NULL, ?2, 0, NULL, 1, 1000)",
                params![v1_space_id.0, alice.user_id().to_hex()],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO channels VALUES (?1, ?2, 'general', 'Old topic', 'text', 0, 0)",
                params![v1_ch_id.0, v1_space_id.0],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO members VALUES (?1, ?2, 2, 'AliceNick', NULL, NULL, NULL, 1000, 0)",
                params![v1_space_id.0, alice.user_id().to_hex()],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO messages VALUES (?1, ?2, ?3, ?4, 'preserved message', NULL, '[]', 1001, NULL, 0)",
                params![v1_msg_id.0, v1_space_id.0, v1_ch_id.0, alice.user_id().to_hex()],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO messages_fts VALUES (?1, ?2, ?3, 'preserved message')",
                params![v1_msg_id.0, v1_space_id.0, v1_ch_id.0],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO reactions VALUES (?1, '👍', ?2)",
                params![v1_msg_id.0, alice.user_id().to_hex()],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO profiles VALUES (?1, 'Alice', 'alice_0001', NULL, NULL, NULL, '#5865F2', 'hi', '', '#5865F2', '#EB459E', '\"Online\"', '', '', 1000)",
                params![alice.user_id().to_hex()],
            )
            .unwrap();
        }

        // 2. Open with Database::open -> migrates v1 -> v2 cleanly without losing data
        let db = Database::open(&db_path).expect("open migrated db");
        {
            let conn = db.conn.lock().unwrap();
            let ver: i64 = conn
                .query_row("PRAGMA user_version", [], |r| r.get(0))
                .unwrap();
            assert_eq!(ver, 4);
        }

        let spaces = db.list_spaces().unwrap();
        assert_eq!(spaces.len(), 1);
        assert_eq!(spaces[0].name, "Legacy Guild");
        assert!(!spaces[0].is_group_dm);
        let channels = db.list_channels(&v1_space_id).unwrap();
        assert_eq!(channels.len(), 1);
        assert_eq!(channels[0].bitrate_kbps, 96);
        let msgs = db.list_messages(&v1_ch_id, 20).unwrap();
        assert_eq!(msgs.len(), 1);
        assert_eq!(msgs[0].content, "preserved message");
        assert_eq!(msgs[0].reactions.get("👍").map(Vec::len), Some(1));
        assert!(!msgs[0].pinned);
        let profiles = db.list_profiles().unwrap();
        assert_eq!(profiles.get(&alice.user_id()).unwrap().display_name, "Alice");

        // 3. Apply signed v2 events and verify every new query method
        let mut last_hlc = None;
        let mut next_hlc = || {
            let h = Hlc::tick(last_hlc);
            last_hlc = Some(h);
            h
        };
        let role_id = RoleId::new();
        let emoji_id = EmojiId::new();
        let sticker_id = StickerId::new();
        let clip_id = SoundboardClipId::new();
        let poll_id = PollId::new();
        let thread_id = ChannelId::new();
        let folder_id = FolderId::new();

        let v2_events = vec![
            SyncEvent::create_signed(
                &alice,
                v1_space_id.clone(),
                next_hlc(),
                EventPayload::GuildRoleUpserted {
                    role: GuildRole {
                        id: role_id.clone(),
                        space_id: v1_space_id.clone(),
                        name: "Core Devs".into(),
                        color_rgb: 0x3BA55D,
                        hoisted: true,
                        position: 5,
                        permissions: permissions::DEFAULT_MEMBER_PERMISSIONS
                            | permissions::MANAGE_CHANNELS,
                        mentionable: true,
                    },
                },
            )
            .unwrap(),
            SyncEvent::create_signed(
                &alice,
                v1_space_id.clone(),
                next_hlc(),
                EventPayload::MemberGuildRolesSet {
                    target_user_id: alice.user_id(),
                    role_ids: vec![role_id.clone()],
                },
            )
            .unwrap(),
            SyncEvent::create_signed(
                &alice,
                v1_space_id.clone(),
                next_hlc(),
                EventPayload::CustomEmojiUpserted {
                    emoji: CustomEmoji {
                        id: emoji_id.clone(),
                        space_id: v1_space_id.clone(),
                        name: "rust_spin".into(),
                        blob_hash: BlobHash::from_bytes(b"emoji"),
                        mime: "image/gif".into(),
                        animated: true,
                        created_by: alice.user_id(),
                        created_at_ms: 2000,
                    },
                },
            )
            .unwrap(),
            SyncEvent::create_signed(
                &alice,
                v1_space_id.clone(),
                next_hlc(),
                EventPayload::CustomStickerUpserted {
                    sticker: CustomSticker {
                        id: sticker_id.clone(),
                        space_id: v1_space_id.clone(),
                        name: "Wave".into(),
                        description: "Hello!".into(),
                        tags: "hi,wave".into(),
                        blob_hash: BlobHash::from_bytes(b"sticker"),
                        mime: "image/webp".into(),
                        animated: true,
                        created_by: alice.user_id(),
                        created_at_ms: 2001,
                    },
                },
            )
            .unwrap(),
            SyncEvent::create_signed(
                &alice,
                v1_space_id.clone(),
                next_hlc(),
                EventPayload::SoundboardClipUpserted {
                    clip: SoundboardClip {
                        id: clip_id.clone(),
                        space_id: v1_space_id.clone(),
                        name: "Vine Boom".into(),
                        emoji: "💥".into(),
                        blob_hash: BlobHash::from_bytes(b"boom"),
                        mime: "audio/ogg".into(),
                        duration_ms: 900,
                        volume_pct: 110,
                        created_by: alice.user_id(),
                        created_at_ms: 2002,
                    },
                },
            )
            .unwrap(),
            SyncEvent::create_signed(
                &alice,
                v1_space_id.clone(),
                next_hlc(),
                EventPayload::MessagePinToggled {
                    message_id: v1_msg_id.clone(),
                    pinned: true,
                },
            )
            .unwrap(),
            SyncEvent::create_signed(
                &bob,
                v1_space_id.clone(),
                next_hlc(),
                EventPayload::SuperReactionAdded {
                    message_id: v1_msg_id.clone(),
                    emoji: "⚡".into(),
                },
            )
            .unwrap(),
            SyncEvent::create_signed(
                &alice,
                v1_space_id.clone(),
                next_hlc(),
                EventPayload::PollCreated {
                    poll: Poll {
                        id: poll_id.clone(),
                        space_id: v1_space_id.clone(),
                        channel_id: v1_ch_id.clone(),
                        message_id: v1_msg_id.clone(),
                        question: "Ship Phase 1?".into(),
                        options: vec![
                            PollOption {
                                text: "Yes".into(),
                                emoji: Some("✅".into()),
                            },
                            PollOption {
                                text: "Yes!!".into(),
                                emoji: Some("🚀".into()),
                            },
                        ],
                        allow_multiselect: true,
                        expires_at_ms: None,
                        closed: false,
                        created_at_ms: 2003,
                        votes: BTreeMap::new(),
                    },
                },
            )
            .unwrap(),
            SyncEvent::create_signed(
                &bob,
                v1_space_id.clone(),
                next_hlc(),
                EventPayload::PollVoteSet {
                    poll_id: poll_id.clone(),
                    option_indices: vec![0, 1],
                },
            )
            .unwrap(),
            SyncEvent::create_signed(
                &alice,
                v1_space_id.clone(),
                next_hlc(),
                EventPayload::ThreadCreated {
                    thread_id: thread_id.clone(),
                    parent_channel_id: v1_ch_id.clone(),
                    starter_message_id: Some(v1_msg_id.clone()),
                    name: "Migration Notes".into(),
                },
            )
            .unwrap(),
            SyncEvent::create_signed(
                &alice,
                v1_space_id.clone(),
                next_hlc(),
                EventPayload::ServerFolderUpserted {
                    folder: ServerFolder {
                        id: folder_id.clone(),
                        name: "Dev Servers".into(),
                        color_rgb: 0x5865F2,
                        position: 0,
                        space_ids: vec![v1_space_id.clone()],
                    },
                },
            )
            .unwrap(),
        ];

        for ev in &v2_events {
            assert!(db.apply_event(ev).unwrap());
        }

        let roles = db.list_guild_roles(&v1_space_id).unwrap();
        assert_eq!(roles.len(), 1);
        assert_eq!(roles[0].name, "Core Devs");

        let members = db.list_members(&v1_space_id).unwrap();
        assert_eq!(members[0].custom_role_ids, vec![role_id]);

        assert_eq!(db.list_custom_emojis(None).unwrap().len(), 1);
        assert_eq!(db.list_custom_emojis(Some(&v1_space_id)).unwrap()[0].name, "rust_spin");
        assert_eq!(db.list_custom_stickers(None).unwrap().len(), 1);
        assert_eq!(db.list_soundboard_clips(&v1_space_id).unwrap()[0].volume_pct, 110);
        assert_eq!(db.list_server_folders().unwrap().len(), 1);

        let pinned = db.list_pinned_messages(&v1_ch_id).unwrap();
        assert_eq!(pinned.len(), 1);
        assert_eq!(pinned[0].thread_id, Some(thread_id.clone()));
        assert_eq!(pinned[0].poll_id, Some(poll_id));
        assert_eq!(pinned[0].super_reactions.get("⚡").map(Vec::len), Some(1));

        let polls = db.list_polls(&v1_ch_id).unwrap();
        assert_eq!(polls.len(), 1);
        assert_eq!(polls[0].votes.get(&0).map(Vec::len), Some(1));
        assert_eq!(polls[0].votes.get(&1).map(Vec::len), Some(1));

        let all_channels = db.list_channels(&v1_space_id).unwrap();
        assert!(all_channels
            .iter()
            .any(|c| c.id == thread_id && c.kind == ChannelKind::Thread));

        // 4. Streaming 4 MiB (16 x 256 KiB) chunked BlobStore transfer + resume + corruption rejection
        let src_file = temp_root.join("payload_4mb.bin");
        let payload: Vec<u8> = (0..(4 * 1024 * 1024))
            .map(|i| ((i * 31 + 17) & 0xFF) as u8)
            .collect();
        fs::write(&src_file, &payload).unwrap();

        let store_a = BlobStore::open(temp_root.join("blobs_a")).unwrap();
        let store_b = BlobStore::open(temp_root.join("blobs_b")).unwrap();
        let (hash, total_bytes) = store_a.put_file_streaming(&src_file).unwrap();
        assert_eq!(total_bytes, payload.len() as u64);
        assert_eq!(store_a.blob_size(&hash).unwrap(), total_bytes);

        let total_chunks = chunk_count(total_bytes, DEFAULT_CHUNK_SIZE);
        assert_eq!(total_chunks, 16);

        // Transfer odd chunks first (out-of-order) and checkpoint at 50%
        let mut bitmap = vec![0u8; 2]; // 16 bits
        let mut completed = 0u32;
        for idx in (1..total_chunks).step_by(2) {
            let chunk = store_a.read_chunk(&hash, idx, DEFAULT_CHUNK_SIZE).unwrap();
            store_b
                .write_partial_chunk(&hash, idx, DEFAULT_CHUNK_SIZE, &chunk)
                .unwrap();
            bitmap[(idx / 8) as usize] |= 1 << (idx % 8);
            completed += 1;
        }
        db.upsert_blob_transfer(
            &BlobTransferRecord {
                blob_hash: hash.clone(),
                space_id: Some(v1_space_id.clone()),
                filename: "payload_4mb.bin".into(),
                total_bytes,
                chunk_size: DEFAULT_CHUNK_SIZE as u32,
                total_chunks,
                completed_chunks: completed,
                state: BlobTransferState::Paused,
                updated_at_ms: 3000,
            },
            &bitmap,
        )
        .unwrap();
        assert_eq!(db.list_active_blob_transfers().unwrap().len(), 1);
        assert_eq!(store_b.total_size_bytes().unwrap(), 0); // .part excluded from finalized cache size!

        // Resume remaining chunks from persisted bitmap
        let (rec, saved_bitmap) = db.get_blob_transfer(&hash).unwrap().unwrap();
        assert_eq!(rec.completed_chunks, 8);
        for idx in 0..rec.total_chunks {
            let have = (saved_bitmap[(idx / 8) as usize] & (1 << (idx % 8))) != 0;
            if !have {
                let chunk = store_a.read_chunk(&hash, idx, DEFAULT_CHUNK_SIZE).unwrap();
                store_b
                    .write_partial_chunk(&hash, idx, DEFAULT_CHUNK_SIZE, &chunk)
                    .unwrap();
            }
        }
        store_b.finalize_partial(&hash, total_bytes).unwrap();
        assert!(store_b.exists(&hash));
        assert_eq!(store_b.get_bytes(&hash).unwrap(), payload);

        // Corrupted partial must return Integrity error and remove `.part`
        let bad_hash = BlobHash::from_bytes(b"expected-good");
        store_b
            .write_partial_chunk(&bad_hash, 0, DEFAULT_CHUNK_SIZE, b"corrupted-bad")
            .unwrap();
        let err = store_b
            .finalize_partial(&bad_hash, b"expected-good".len() as u64)
            .unwrap_err();
        assert!(matches!(err, StorageError::Integrity(_)));
        assert!(!store_b.partial_path(&bad_hash).exists());

        let _ = fs::remove_dir_all(&temp_root);
    }
}
