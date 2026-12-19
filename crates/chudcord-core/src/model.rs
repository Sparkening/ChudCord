use std::collections::BTreeMap;

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{crypto::SpaceKey, identity::UserId, CoreError, CoreResult};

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

    pub fn is_dm(&self) -> bool {
        self.0.starts_with("dm:")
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
    pub updated_at_ms: i64,
}

impl UserProfile {
    pub fn default_for(user_id: UserId) -> Self {
        let short = user_id.short_id();
        Self {
            user_id,
            display_name: format!("User-{short}"),
            handle: format!("chud_{}", &short[..6.min(short.len())]),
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
            updated_at_ms: 0,
        }
    }
}

/// Per-Space profile override (nickname & optional Space-specific avatar).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpaceMemberProfile {
    pub nickname: Option<String>,
    pub avatar_blob: Option<BlobHash>,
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Space {
    pub id: SpaceId,
    pub name: String,
    pub description: String,
    pub icon_blob: Option<BlobHash>,
    pub owner_id: UserId,
    pub is_dm: bool,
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
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    pub space_id: SpaceId,
    pub user_id: UserId,
    pub role: Role,
    pub nickname: Option<String>,
    pub space_avatar_blob: Option<BlobHash>,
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
    pub created_at_ms: i64,
    pub edited_at_ms: Option<i64>,
    pub deleted: bool,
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
}
