use std::collections::BTreeMap;

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{crypto::SpaceKey, identity::UserId, CoreError, CoreResult};

/// Nitro-unlocked maximum message length (exceeds 4,000-char requirement).
pub const MAX_MESSAGE_CHARS: usize = 8_000;

/// Bitmask permission flags for custom guild roles.
pub mod permissions {
    pub const VIEW_CHANNELS: u64 = 1 << 0;
    pub const SEND_MESSAGES: u64 = 1 << 1;
    pub const MANAGE_MESSAGES: u64 = 1 << 2;
    pub const MANAGE_CHANNELS: u64 = 1 << 3;
    pub const MANAGE_ROLES: u64 = 1 << 4;
    pub const MANAGE_GUILD: u64 = 1 << 5;
    pub const KICK_MEMBERS: u64 = 1 << 6;
    pub const CONNECT_VOICE: u64 = 1 << 7;
    pub const SPEAK_VOICE: u64 = 1 << 8;
    pub const STREAM_VIDEO: u64 = 1 << 9;
    pub const USE_SOUNDBOARD: u64 = 1 << 10;
    pub const MANAGE_EXPRESSIONS: u64 = 1 << 11;
    pub const CREATE_THREADS: u64 = 1 << 12;
    pub const ADMINISTRATOR: u64 = 1 << 31;

    pub const DEFAULT_MEMBER_PERMISSIONS: u64 = VIEW_CHANNELS
        | SEND_MESSAGES
        | CONNECT_VOICE
        | SPEAK_VOICE
        | STREAM_VIDEO
        | USE_SOUNDBOARD
        | CREATE_THREADS;

    pub fn has_permission(mask: u64, flag: u64) -> bool {
        (mask & ADMINISTRATOR) != 0 || (mask & flag) == flag
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SpaceId(pub String);

impl SpaceId {
    pub fn new() -> Self {
        Self(Uuid::new_v4().to_string())
    }

    /// Deterministic SpaceId for a 1:1 DM thread between two users.
    pub fn for_dm(a: UserId, b: UserId) -> Self {
        let (first, second) = if a <= b { (a, b) } else { (b, a) };
        let mut hasher = blake3::Hasher::new();
        hasher.update(b"chudcord-dm-space-v1");
        hasher.update(&first.0);
        hasher.update(&second.0);
        Self(format!("dm:{}", hasher.finalize().to_hex()))
    }

    /// Unique SpaceId for an encrypted multi-member Group DM.
    pub fn for_group_dm() -> Self {
        Self(format!("gdm:{}", Uuid::new_v4()))
    }

    pub fn is_dm(&self) -> bool {
        self.0.starts_with("dm:")
    }

    pub fn is_group_dm(&self) -> bool {
        self.0.starts_with("gdm:")
    }
}

impl Default for SpaceId {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ChannelId(pub String);

impl ChannelId {
    pub fn new() -> Self {
        Self(Uuid::new_v4().to_string())
    }
}

impl Default for ChannelId {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct MessageId(pub String);

impl MessageId {
    pub fn new() -> Self {
        Self(Uuid::new_v4().to_string())
    }
}

impl Default for MessageId {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct RoleId(pub String);

impl RoleId {
    pub fn new() -> Self {
        Self(Uuid::new_v4().to_string())
    }
}

impl Default for RoleId {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct FolderId(pub String);

impl FolderId {
    pub fn new() -> Self {
        Self(Uuid::new_v4().to_string())
    }
}

impl Default for FolderId {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct EmojiId(pub String);

impl EmojiId {
    pub fn new() -> Self {
        Self(Uuid::new_v4().to_string())
    }
}

impl Default for EmojiId {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct StickerId(pub String);

impl StickerId {
    pub fn new() -> Self {
        Self(Uuid::new_v4().to_string())
    }
}

impl Default for StickerId {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SoundboardClipId(pub String);

impl SoundboardClipId {
    pub fn new() -> Self {
        Self(Uuid::new_v4().to_string())
    }
}

impl Default for SoundboardClipId {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PollId(pub String);

impl PollId {
    pub fn new() -> Self {
        Self(Uuid::new_v4().to_string())
    }
}

impl Default for PollId {
    fn default() -> Self {
        Self::new()
    }
}

/// Content-addressed BLAKE3 hash for avatars, banners, images, and file attachments.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BlobHash(pub String);

impl BlobHash {
    pub fn from_bytes(bytes: &[u8]) -> Self {
        Self(blake3::hash(bytes).to_hex().to_string())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChannelKind {
    Text,
    Voice,
    Category,
    Stage,
    Forum,
    Thread,
}

impl ChannelKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            ChannelKind::Text => "text",
            ChannelKind::Voice => "voice",
            ChannelKind::Category => "category",
            ChannelKind::Stage => "stage",
            ChannelKind::Forum => "forum",
            ChannelKind::Thread => "thread",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s {
            "voice" => ChannelKind::Voice,
            "category" => ChannelKind::Category,
            "stage" => ChannelKind::Stage,
            "forum" => ChannelKind::Forum,
            "thread" => ChannelKind::Thread,
            _ => ChannelKind::Text,
        }
    }
}

/// Custom hoisted guild role with arbitrary RGB color and permission bitmask.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuildRole {
    pub id: RoleId,
    pub space_id: SpaceId,
    pub name: String,
    pub color_rgb: u32,
    pub hoisted: bool,
    pub position: i32,
    pub permissions: u64,
    pub mentionable: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Role {
    Member = 0,
    Admin = 1,
    Owner = 2,
}

impl Role {
    pub fn label(&self) -> &'static str {
        match self {
            Role::Owner => "Owner",
            Role::Admin => "Admin",
            Role::Member => "Member",
        }
    }

    pub fn can_manage_channels(&self) -> bool {
        matches!(self, Role::Owner | Role::Admin)
    }

    pub fn can_kick(&self, target: Role) -> bool {
        match self {
            Role::Owner => target != Role::Owner,
            Role::Admin => target == Role::Member,
            Role::Member => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PresenceStatus {
    Online,
    Idle,
    DoNotDisturb,
    Invisible,
    Offline,
}

impl PresenceStatus {
    pub fn label(&self) -> &'static str {
        match self {
            PresenceStatus::Online => "Online",
            PresenceStatus::Idle => "Idle",
            PresenceStatus::DoNotDisturb => "Do Not Disturb",
            PresenceStatus::Invisible => "Invisible",
            PresenceStatus::Offline => "Offline",
        }
    }

    pub fn all_selectable() -> &'static [PresenceStatus] {
        &[
            PresenceStatus::Online,
            PresenceStatus::Idle,
            PresenceStatus::DoNotDisturb,
            PresenceStatus::Invisible,
        ]
    }
}

impl std::fmt::Display for PresenceStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

/// Free "Nitro-grade" global user profile synced P2P.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserProfile {
    pub user_id: UserId,
    pub display_name: String,
    pub handle: String,
    pub avatar_blob: Option<BlobHash>,
    pub avatar_mime: Option<String>,
    pub banner_blob: Option<BlobHash>,
    pub banner_color: String,
    pub bio: String,
    pub pronouns: String,
    pub accent_primary: String,
    pub accent_secondary: String,
    pub presence: PresenceStatus,
    pub custom_status_text: String,
    pub custom_status_emoji: String,
    #[serde(default)]
    pub avatar_decoration: Option<String>,
    #[serde(default)]
    pub profile_effect: Option<String>,
    #[serde(default)]
    pub display_name_style: Option<String>,
    #[serde(default)]
    pub profile_frame: Option<String>,
    #[serde(default)]
    pub typing_style: Option<String>,
    #[serde(default)]
    pub custom_typing_text: Option<String>,
    pub updated_at_ms: i64,
}

impl UserProfile {
    pub fn default_for(user_id: UserId) -> Self {
        let short = user_id.short_id();
        let os_user = std::env::var("USERNAME")
            .or_else(|_| std::env::var("USER"))
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let display_name = os_user.clone().unwrap_or_else(|| format!("Chud-{}", &short[..4]));
        let handle_base: String = display_name
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
            .take(14)
            .collect::<String>()
            .to_ascii_lowercase();
        let handle = if handle_base.is_empty() {
            format!("chud_{}", &short[..4])
        } else {
            format!("{}_{}", handle_base, &short[..4])
        };
        Self {
            user_id,
            display_name,
            handle,
            avatar_blob: None,
            avatar_mime: None,
            banner_blob: None,
            banner_color: "#5865F2".into(),
            bio: String::new(),
            pronouns: String::new(),
            accent_primary: "#5865F2".into(),
            accent_secondary: "#EB459E".into(),
            presence: PresenceStatus::Online,
            custom_status_text: String::new(),
            custom_status_emoji: String::new(),
            avatar_decoration: None,
            profile_effect: None,
            display_name_style: None,
            profile_frame: None,
            typing_style: None,
            custom_typing_text: None,
            updated_at_ms: 0,
        }
    }
}

/// Per-Space profile override (nickname, avatar, banner, bio, decoration, frame).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpaceMemberProfile {
    pub nickname: Option<String>,
    pub avatar_blob: Option<BlobHash>,
    #[serde(default)]
    pub banner_blob: Option<BlobHash>,
    #[serde(default)]
    pub bio: Option<String>,
    #[serde(default)]
    pub avatar_decoration: Option<String>,
    #[serde(default)]
    pub profile_frame: Option<String>,
    pub updated_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttachmentRef {
    pub hash: BlobHash,
    pub filename: String,
    pub mime: String,
    pub size_bytes: u64,
}

impl AttachmentRef {
    pub fn is_image(&self) -> bool {
        self.mime.starts_with("image/")
    }
}

fn default_channel_bitrate_kbps() -> u32 {
    96
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Space {
    pub id: SpaceId,
    pub name: String,
    pub description: String,
    pub icon_blob: Option<BlobHash>,
    #[serde(default)]
    pub banner_blob: Option<BlobHash>,
    #[serde(default)]
    pub splash_blob: Option<BlobHash>,
    #[serde(default)]
    pub vanity_slug: Option<String>,
    pub owner_id: UserId,
    pub is_dm: bool,
    #[serde(default)]
    pub is_group_dm: bool,
    pub dm_peer_id: Option<UserId>,
    pub current_epoch: u32,
    pub created_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Channel {
    pub id: ChannelId,
    pub space_id: SpaceId,
    pub name: String,
    pub topic: String,
    pub kind: ChannelKind,
    pub position: i32,
    #[serde(default)]
    pub category_id: Option<ChannelId>,
    #[serde(default)]
    pub parent_channel_id: Option<ChannelId>,
    #[serde(default = "default_channel_bitrate_kbps")]
    pub bitrate_kbps: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    pub space_id: SpaceId,
    pub user_id: UserId,
    pub role: Role,
    pub nickname: Option<String>,
    pub space_avatar_blob: Option<BlobHash>,
    #[serde(default)]
    pub space_banner_blob: Option<BlobHash>,
    #[serde(default)]
    pub space_bio: Option<String>,
    #[serde(default)]
    pub space_avatar_decoration: Option<String>,
    #[serde(default)]
    pub space_profile_frame: Option<String>,
    #[serde(default)]
    pub custom_role_ids: Vec<RoleId>,
    pub x25519_public: Option<[u8; 32]>,
    pub endpoint_hint: Option<String>,
    pub joined_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub id: MessageId,
    pub space_id: SpaceId,
    pub channel_id: ChannelId,
    pub author_id: UserId,
    pub content: String,
    pub reply_to: Option<MessageId>,
    pub attachments: Vec<AttachmentRef>,
    /// emoji -> list of UserIds who reacted
    pub reactions: BTreeMap<String, Vec<UserId>>,
    /// emoji -> list of UserIds who super-reacted
    #[serde(default)]
    pub super_reactions: BTreeMap<String, Vec<UserId>>,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub thread_id: Option<ChannelId>,
    #[serde(default)]
    pub poll_id: Option<PollId>,
    pub created_at_ms: i64,
    pub edited_at_ms: Option<i64>,
    pub deleted: bool,
}

/// Collapsible server folder on the 72px Server Rail.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerFolder {
    pub id: FolderId,
    pub name: String,
    pub color_rgb: u32,
    pub position: i32,
    pub space_ids: Vec<SpaceId>,
}

/// Global custom static or animated emoji (guild-owned, usable everywhere).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomEmoji {
    pub id: EmojiId,
    pub space_id: SpaceId,
    pub name: String,
    pub blob_hash: BlobHash,
    pub mime: String,
    pub animated: bool,
    pub created_by: UserId,
    pub created_at_ms: i64,
}

/// Custom static or animated sticker (guild-owned, usable everywhere).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomSticker {
    pub id: StickerId,
    pub space_id: SpaceId,
    pub name: String,
    pub description: String,
    pub tags: String,
    pub blob_hash: BlobHash,
    pub mime: String,
    pub animated: bool,
    pub created_by: UserId,
    pub created_at_ms: i64,
}

fn default_soundboard_volume_pct() -> u16 {
    100
}

/// Custom P2P voice-channel soundboard clip.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SoundboardClip {
    pub id: SoundboardClipId,
    pub space_id: SpaceId,
    pub name: String,
    pub emoji: String,
    pub blob_hash: BlobHash,
    pub mime: String,
    pub duration_ms: u32,
    /// Volume percentage (0..=200), stored as integer so `Eq` is derived cleanly.
    #[serde(default = "default_soundboard_volume_pct")]
    pub volume_pct: u16,
    pub created_by: UserId,
    pub created_at_ms: i64,
}

impl SoundboardClip {
    pub fn volume_f32(&self) -> f32 {
        (self.volume_pct.min(200) as f32) / 100.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PollOption {
    pub text: String,
    #[serde(default)]
    pub emoji: Option<String>,
}

/// Interactive P2P poll attached to a chat message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Poll {
    pub id: PollId,
    pub space_id: SpaceId,
    pub channel_id: ChannelId,
    pub message_id: MessageId,
    pub question: String,
    pub options: Vec<PollOption>,
    #[serde(default)]
    pub allow_multiselect: bool,
    #[serde(default)]
    pub expires_at_ms: Option<i64>,
    #[serde(default)]
    pub closed: bool,
    pub created_at_ms: i64,
    #[serde(default)]
    pub votes: BTreeMap<usize, Vec<UserId>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlobTransferState {
    Pending,
    InProgress,
    Paused,
    Completed,
    Failed,
}

impl BlobTransferState {
    pub fn as_str(&self) -> &'static str {
        match self {
            BlobTransferState::Pending => "pending",
            BlobTransferState::InProgress => "in_progress",
            BlobTransferState::Paused => "paused",
            BlobTransferState::Completed => "completed",
            BlobTransferState::Failed => "failed",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s {
            "in_progress" => BlobTransferState::InProgress,
            "paused" => BlobTransferState::Paused,
            "completed" => BlobTransferState::Completed,
            "failed" => BlobTransferState::Failed,
            _ => BlobTransferState::Pending,
        }
    }
}

/// Persistent checkpoint record for resumable 256 KiB chunked P2P blob transfers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlobTransferRecord {
    pub blob_hash: BlobHash,
    pub space_id: Option<SpaceId>,
    pub filename: String,
    pub total_bytes: u64,
    pub chunk_size: u32,
    pub total_chunks: u32,
    pub completed_chunks: u32,
    pub state: BlobTransferState,
    pub updated_at_ms: i64,
}

/// Network reachability hint for bootstrapping an Iroh P2P connection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerHint {
    pub endpoint_id: String,
    pub relay_url: Option<String>,
    pub direct_addrs: Vec<String>,
}

/// Shareable invite ticket for joining a Space over P2P (`chudcord://invite/<base64url>`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InviteTicket {
    pub version: u8,
    pub space_id: SpaceId,
    pub space_name: String,
    pub space_key: SpaceKey,
    pub inviter_user_id: UserId,
    #[serde(default)]
    pub vanity_slug: Option<String>,
    pub bootstrap_peers: Vec<PeerHint>,
}

impl InviteTicket {
    pub const PREFIX: &'static str = "chudcord://invite/";

    pub fn encode(&self) -> CoreResult<String> {
        let json = serde_json::to_vec(self)
            .map_err(|e| CoreError::Serialization(e.to_string()))?;
        Ok(format!("{}{}", Self::PREFIX, URL_SAFE_NO_PAD.encode(json)))
    }

    pub fn decode(raw: &str) -> CoreResult<Self> {
        let payload = raw
            .trim()
            .strip_prefix(Self::PREFIX)
            .ok_or_else(|| CoreError::InvalidFormat("invite must start with chudcord://invite/".into()))?;
        let bytes = URL_SAFE_NO_PAD
            .decode(payload)
            .map_err(|e| CoreError::InvalidFormat(format!("invalid invite base64: {e}")))?;
        serde_json::from_slice(&bytes)
            .map_err(|e| CoreError::InvalidFormat(format!("invalid invite payload: {e}")))
    }
}

/// Shareable friend/DM contact ticket (`chudcord://user/<base64url>`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FriendTicket {
    pub version: u8,
    pub user_id: UserId,
    pub display_name: String,
    pub x25519_public: [u8; 32],
    pub peer_hint: PeerHint,
}

impl FriendTicket {
    pub const PREFIX: &'static str = "chudcord://user/";

    pub fn encode(&self) -> CoreResult<String> {
        let json = serde_json::to_vec(self)
            .map_err(|e| CoreError::Serialization(e.to_string()))?;
        Ok(format!("{}{}", Self::PREFIX, URL_SAFE_NO_PAD.encode(json)))
    }

    pub fn decode(raw: &str) -> CoreResult<Self> {
        let payload = raw
            .trim()
            .strip_prefix(Self::PREFIX)
            .ok_or_else(|| CoreError::InvalidFormat("friend code must start with chudcord://user/".into()))?;
        let bytes = URL_SAFE_NO_PAD
            .decode(payload)
            .map_err(|e| CoreError::InvalidFormat(format!("invalid friend code base64: {e}")))?;
        serde_json::from_slice(&bytes)
            .map_err(|e| CoreError::InvalidFormat(format!("invalid friend code payload: {e}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::LocalIdentity;

    #[test]
    fn invite_and_friend_ticket_roundtrip() {
        let id = LocalIdentity::generate("PC");
        let invite = InviteTicket {
            version: 1,
            space_id: SpaceId::new(),
            space_name: "The Boys".into(),
            space_key: SpaceKey::generate(1),
            inviter_user_id: id.user_id(),
            vanity_slug: Some("the-boys".into()),
            bootstrap_peers: vec![PeerHint {
                endpoint_id: "abc123".into(),
                relay_url: Some("https://relay.example".into()),
                direct_addrs: vec![],
            }],
        };
        let encoded = invite.encode().expect("encode");
        assert!(encoded.starts_with(InviteTicket::PREFIX));
        let decoded = InviteTicket::decode(&encoded).expect("decode");
        assert_eq!(invite, decoded);

        let friend = FriendTicket {
            version: 1,
            user_id: id.user_id(),
            display_name: "Alice".into(),
            x25519_public: id.x25519_public(),
            peer_hint: PeerHint {
                endpoint_id: "abc123".into(),
                relay_url: None,
                direct_addrs: vec![],
            },
        };
        let f_enc = friend.encode().expect("encode friend");
        let f_dec = FriendTicket::decode(&f_enc).expect("decode friend");
        assert_eq!(friend, f_dec);
    }

    #[test]
    fn role_permissions_and_v1_serde_compat() {
        use crate::events::{EventPayload, Hlc, SyncEvent};

        // Permission bitmask checks
        assert!(permissions::has_permission(
            permissions::DEFAULT_MEMBER_PERMISSIONS,
            permissions::SEND_MESSAGES
        ));
        assert!(permissions::has_permission(
            permissions::DEFAULT_MEMBER_PERMISSIONS,
            permissions::USE_SOUNDBOARD
        ));
        assert!(!permissions::has_permission(
            permissions::DEFAULT_MEMBER_PERMISSIONS,
            permissions::MANAGE_ROLES
        ));
        assert!(permissions::has_permission(
            permissions::ADMINISTRATOR,
            permissions::MANAGE_ROLES
        ));

        let id = LocalIdentity::generate("TestPC");
        let uid_json = serde_json::to_string(&id.user_id()).unwrap();

        // v1-format UserProfile JSON (missing avatar_decoration, profile_effect)
        let v1_profile_json = format!(
            r##"{{
                "user_id": {uid_json},
                "display_name": "LegacyUser",
                "handle": "legacy_0001",
                "avatar_blob": null,
                "avatar_mime": null,
                "banner_blob": null,
                "banner_color": "#5865F2",
                "bio": "hello",
                "pronouns": "",
                "accent_primary": "#5865F2",
                "accent_secondary": "#EB459E",
                "presence": "Online",
                "custom_status_text": "",
                "custom_status_emoji": "",
                "updated_at_ms": 123
            }}"##
        );
        let profile: UserProfile = serde_json::from_str(&v1_profile_json).expect("v1 profile");
        assert_eq!(profile.avatar_decoration, None);
        assert_eq!(profile.profile_effect, None);

        // v1-format Space JSON (missing banner_blob, vanity_slug, is_group_dm)
        let v1_space_json = format!(
            r#"{{
                "id": "space-1",
                "name": "Old Guild",
                "description": "",
                "icon_blob": null,
                "owner_id": {uid_json},
                "is_dm": false,
                "dm_peer_id": null,
                "current_epoch": 1,
                "created_at_ms": 100
            }}"#
        );
        let space: Space = serde_json::from_str(&v1_space_json).expect("v1 space");
        assert_eq!(space.banner_blob, None);
        assert_eq!(space.vanity_slug, None);
        assert!(!space.is_group_dm);

        // v1-format ChatMessage JSON (missing super_reactions, pinned, thread_id, poll_id)
        let v1_msg_json = format!(
            r#"{{
                "id": "msg-1",
                "space_id": "space-1",
                "channel_id": "ch-1",
                "author_id": {uid_json},
                "content": "legacy message",
                "reply_to": null,
                "attachments": [],
                "reactions": {{}},
                "created_at_ms": 101,
                "edited_at_ms": null,
                "deleted": false
            }}"#
        );
        let msg: ChatMessage = serde_json::from_str(&v1_msg_json).expect("v1 msg");
        assert!(!msg.pinned);
        assert!(msg.super_reactions.is_empty());
        assert_eq!(msg.thread_id, None);
        assert_eq!(msg.poll_id, None);

        // Sign & verify 4,500-char message + Nitro event payloads
        let space_id = SpaceId::new();
        let ch_id = ChannelId::new();
        let long_text = "x".repeat(4_500);
        assert!(long_text.len() < MAX_MESSAGE_CHARS);
        let long_msg = SyncEvent::create_signed(
            &id,
            space_id.clone(),
            Hlc::tick(None),
            EventPayload::MessagePosted {
                message_id: MessageId::new(),
                channel_id: ch_id.clone(),
                content: long_text,
                reply_to: None,
                attachments: vec![],
            },
        )
        .expect("sign long msg");
        long_msg.verify().expect("verify long msg");

        let role_ev = SyncEvent::create_signed(
            &id,
            space_id.clone(),
            Hlc::tick(Some(long_msg.hlc)),
            EventPayload::GuildRoleUpserted {
                role: GuildRole {
                    id: RoleId::new(),
                    space_id: space_id.clone(),
                    name: "Founders".into(),
                    color_rgb: 0xFF73FA,
                    hoisted: true,
                    position: 10,
                    permissions: permissions::ADMINISTRATOR,
                    mentionable: true,
                },
            },
        )
        .expect("sign role");
        role_ev.verify().expect("verify role");

        let emoji_ev = SyncEvent::create_signed(
            &id,
            space_id.clone(),
            Hlc::tick(Some(role_ev.hlc)),
            EventPayload::CustomEmojiUpserted {
                emoji: CustomEmoji {
                    id: EmojiId::new(),
                    space_id: space_id.clone(),
                    name: "pepe_dance".into(),
                    blob_hash: BlobHash::from_bytes(b"gif-bytes"),
                    mime: "image/gif".into(),
                    animated: true,
                    created_by: id.user_id(),
                    created_at_ms: 1000,
                },
            },
        )
        .expect("sign emoji");
        emoji_ev.verify().expect("verify emoji");

        let clip = SoundboardClip {
            id: SoundboardClipId::new(),
            space_id: space_id.clone(),
            name: "Airhorn".into(),
            emoji: "📢".into(),
            blob_hash: BlobHash::from_bytes(b"opus-bytes"),
            mime: "audio/ogg".into(),
            duration_ms: 1200,
            volume_pct: 125,
            created_by: id.user_id(),
            created_at_ms: 1001,
        };
        assert!((clip.volume_f32() - 1.25).abs() < 1e-6);
        let clip_ev = SyncEvent::create_signed(
            &id,
            space_id.clone(),
            Hlc::tick(Some(emoji_ev.hlc)),
            EventPayload::SoundboardClipUpserted { clip },
        )
        .expect("sign clip");
        clip_ev.verify().expect("verify clip");

        let poll_ev = SyncEvent::create_signed(
            &id,
            space_id.clone(),
            Hlc::tick(Some(clip_ev.hlc)),
            EventPayload::PollCreated {
                poll: Poll {
                    id: PollId::new(),
                    space_id,
                    channel_id: ch_id,
                    message_id: MessageId::new(),
                    question: "Best codec?".into(),
                    options: vec![
                        PollOption {
                            text: "Opus 384kbps".into(),
                            emoji: Some("🎧".into()),
                        },
                        PollOption {
                            text: "Tile-Delta 4K60".into(),
                            emoji: None,
                        },
                    ],
                    allow_multiselect: false,
                    expires_at_ms: None,
                    closed: false,
                    created_at_ms: 1002,
                    votes: BTreeMap::new(),
                },
            },
        )
        .expect("sign poll");
        poll_ev.verify().expect("verify poll");
    }
}
