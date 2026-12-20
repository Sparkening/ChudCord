use std::collections::BTreeMap;

use chrono::Utc;
use ed25519_dalek::{Signature, Verifier};
use serde::{Deserialize, Serialize};

use crate::{
    crypto::EncryptedEnvelope,
    identity::{DeviceCertificate, LocalIdentity, UserId},
    model::{
        AttachmentRef, BlobHash, ChannelId, ChannelKind, CustomEmoji, CustomSticker, EmojiId,
        FolderId, GuildRole, MessageId, Poll, PollId, Role, RoleId, ServerFolder, SoundboardClip,
        SoundboardClipId, SpaceId, SpaceMemberProfile, StickerId, UserProfile,
    },
    CoreError, CoreResult,
};

/// Hybrid Logical Clock for deterministic causal ordering across offline/online peers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Hlc {
    pub physical_ms: i64,
    pub logical: u32,
}

impl Hlc {
    pub fn now() -> Self {
        Self {
            physical_ms: Utc::now().timestamp_millis(),
            logical: 0,
        }
    }

    pub fn tick(last: Option<Hlc>) -> Self {
        let now_ms = Utc::now().timestamp_millis();
        match last {
            Some(prev) if now_ms <= prev.physical_ms => Self {
                physical_ms: prev.physical_ms,
                logical: prev.logical.saturating_add(1),
            },
            _ => Self {
                physical_ms: now_ms,
                logical: 0,
            },
        }
    }
}

/// Content-addressed BLAKE3 hash uniquely identifying a SyncEvent.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct EventId(pub String);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EventPayload {
    SpaceCreated {
        name: String,
        description: String,
        is_dm: bool,
        dm_peer_id: Option<UserId>,
        default_text_channel_id: ChannelId,
        default_voice_channel_id: Option<ChannelId>,
    },
    SpaceUpdated {
        name: String,
        description: String,
        icon_blob: Option<BlobHash>,
    },
    ChannelCreated {
        channel_id: ChannelId,
        name: String,
        topic: String,
        kind: ChannelKind,
        position: i32,
    },
    ChannelUpdated {
        channel_id: ChannelId,
        name: String,
        topic: String,
    },
    ChannelDeleted {
        channel_id: ChannelId,
    },
    MemberJoined {
        user_id: UserId,
        role: Role,
        x25519_public: [u8; 32],
        endpoint_hint: Option<String>,
    },
    MemberRoleUpdated {
        target_user_id: UserId,
        role: Role,
    },
    MemberKicked {
        target_user_id: UserId,
    },
    KeyEpochRotated {
        new_epoch: u32,
        /// Recipient UserId hex -> sealed SpaceKey envelope
        sealed_keys: BTreeMap<String, EncryptedEnvelope>,
    },
    MessagePosted {
        message_id: MessageId,
        channel_id: ChannelId,
        content: String,
        reply_to: Option<MessageId>,
        attachments: Vec<AttachmentRef>,
    },
    MessageEdited {
        message_id: MessageId,
        new_content: String,
    },
    MessageDeleted {
        message_id: MessageId,
    },
    ReactionAdded {
        message_id: MessageId,
        emoji: String,
    },
    ReactionRemoved {
        message_id: MessageId,
        emoji: String,
    },
    ProfileUpdated {
        profile: UserProfile,
    },
    SpaceMemberProfileUpdated {
        member_profile: SpaceMemberProfile,
    },
    SpaceBrandingUpdated {
        banner_blob: Option<BlobHash>,
        #[serde(default)]
        splash_blob: Option<BlobHash>,
        vanity_slug: Option<String>,
    },
    GroupDmCreated {
        name: String,
        member_ids: Vec<UserId>,
        default_text_channel_id: ChannelId,
        default_voice_channel_id: Option<ChannelId>,
    },
    ChannelHierarchyUpdated {
        channel_id: ChannelId,
        category_id: Option<ChannelId>,
        position: i32,
        bitrate_kbps: u32,
    },
    ThreadCreated {
        thread_id: ChannelId,
        parent_channel_id: ChannelId,
        starter_message_id: Option<MessageId>,
        name: String,
    },
    GuildRoleUpserted {
        role: GuildRole,
    },
    GuildRoleDeleted {
        role_id: RoleId,
    },
    MemberGuildRolesSet {
        target_user_id: UserId,
        role_ids: Vec<RoleId>,
    },
    MessagePinToggled {
        message_id: MessageId,
        pinned: bool,
    },
    SuperReactionAdded {
        message_id: MessageId,
        emoji: String,
    },
    CustomEmojiUpserted {
        emoji: CustomEmoji,
    },
    CustomEmojiDeleted {
        emoji_id: EmojiId,
    },
    CustomStickerUpserted {
        sticker: CustomSticker,
    },
    CustomStickerDeleted {
        sticker_id: StickerId,
    },
    SoundboardClipUpserted {
        clip: SoundboardClip,
    },
    SoundboardClipDeleted {
        clip_id: SoundboardClipId,
    },
    PollCreated {
        poll: Poll,
    },
    PollVoteSet {
        poll_id: PollId,
        option_indices: Vec<usize>,
    },
    ServerFolderUpserted {
        folder: ServerFolder,
    },
    ServerFolderDeleted {
        folder_id: FolderId,
    },
}

/// Immutable, signed CRDT log entry replicated between peers in a Space or DM.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncEvent {
    pub event_id: EventId,
    pub space_id: SpaceId,
    pub hlc: Hlc,
    pub author_cert: DeviceCertificate,
    pub payload: EventPayload,
    pub signature: Vec<u8>,
}

impl SyncEvent {
    fn canonical_body(
        space_id: &SpaceId,
        hlc: &Hlc,
        author_cert: &DeviceCertificate,
        payload: &EventPayload,
    ) -> CoreResult<Vec<u8>> {
        #[derive(Serialize)]
        struct Body<'a> {
            space_id: &'a SpaceId,
            hlc: &'a Hlc,
            author_user_id: UserId,
            author_device_id: crate::identity::DeviceId,
            payload: &'a EventPayload,
        }
        serde_json::to_vec(&Body {
            space_id,
            hlc,
            author_user_id: author_cert.user_id,
            author_device_id: author_cert.device_id,
            payload,
        })
        .map_err(|e| CoreError::Serialization(e.to_string()))
    }

    pub fn create_signed(
        identity: &LocalIdentity,
        space_id: SpaceId,
        hlc: Hlc,
        payload: EventPayload,
    ) -> CoreResult<Self> {
        let body = Self::canonical_body(&space_id, &hlc, &identity.certificate, &payload)?;
        let event_id = EventId(blake3::hash(&body).to_hex().to_string());
        let signature = identity.sign_with_device(&body);
        Ok(Self {
            event_id,
            space_id,
            hlc,
            author_cert: identity.certificate.clone(),
            payload,
            signature,
        })
    }

    pub fn author_id(&self) -> UserId {
        self.author_cert.user_id
    }

    /// Cryptographically verify the event's BLAKE3 EventId, device certificate, and device signature.
    pub fn verify(&self) -> CoreResult<()> {
        self.author_cert.verify()?;
        let body =
            Self::canonical_body(&self.space_id, &self.hlc, &self.author_cert, &self.payload)?;
        let expected_id = EventId(blake3::hash(&body).to_hex().to_string());
        if self.event_id != expected_id {
            return Err(CoreError::InvalidSignature("event_id hash mismatch".into()));
        }
        let vk = self.author_cert.device_id.verifying_key()?;
        let sig_bytes: [u8; 64] = self
            .signature
            .as_slice()
            .try_into()
            .map_err(|_| CoreError::InvalidSignature("event signature must be 64 bytes".into()))?;
        let sig = Signature::from_bytes(&sig_bytes);
        vk.verify(&body, &sig)
            .map_err(|e| CoreError::InvalidSignature(format!("event signature invalid: {e}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_event_verifies_and_detects_tampering() {
        let id = LocalIdentity::generate("Desktop");
        let mut ev = SyncEvent::create_signed(
            &id,
            SpaceId::new(),
            Hlc::now(),
            EventPayload::MessagePosted {
                message_id: MessageId::new(),
                channel_id: ChannelId::new(),
                content: "Hello decentralized world!".into(),
                reply_to: None,
                attachments: vec![],
            },
        )
        .expect("sign");

        ev.verify().expect("should verify");

        if let EventPayload::MessagePosted { ref mut content, .. } = ev.payload {
            *content = "Tampered!".into();
        }
        assert!(ev.verify().is_err());
    }
}
