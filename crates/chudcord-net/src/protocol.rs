use chudcord_core::{
    crypto::EncryptedEnvelope,
    events::EventId,
    identity::{DeviceCertificate, UserId},
    model::{BlobHash, ChannelId, PeerHint, PresenceStatus, SpaceId, UserProfile},
};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

pub const CHUDCORD_SYNC_ALPN: &[u8] = b"/chudcord/sync/2";
pub const MAX_FRAME_BYTES: usize = 24 * 1024 * 1024; // 24 MiB

/// Live ephemeral state of a participant sitting in a Voice Channel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceParticipantState {
    pub space_id: SpaceId,
    pub channel_id: Option<ChannelId>,
    pub user_id: UserId,
    pub muted: bool,
    pub deafened: bool,
    pub sharing_screen: bool,
    #[serde(default)]
    pub camera_on: bool,
    pub stream_title: Option<String>,
    pub peer_hint: PeerHint,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum WireRequest {
    /// Push a single newly created Space/DM event (encrypted with SpaceKey).
    PushEvent {
        space_id: SpaceId,
        envelope: EncryptedEnvelope,
        sender_hint: PeerHint,
    },
    /// Two-way anti-entropy frontier sync + Peer Exchange (PEX).
    SyncFrontier {
        space_id: SpaceId,
        known_event_ids: Vec<EventId>,
        sender_hint: PeerHint,
        known_peers: Vec<PeerHint>,
    },
    /// One-way automatic 1:1 E2EE Direct Message establishment!
    DmHandshake {
        dm_space_id: SpaceId,
        initiator_cert: DeviceCertificate,
        initiator_profile: UserProfile,
        initiator_hint: PeerHint,
    },
    /// One-way automatic Group DM establishment with sealed SpaceKey!
    GroupDmInvite {
        space_id: SpaceId,
        name: String,
        sealed_space_key: EncryptedEnvelope,
        initiator_cert: DeviceCertificate,
        initiator_profile: UserProfile,
        initiator_hint: PeerHint,
        peer_hints: Vec<PeerHint>,
    },
    MeshHeartbeat {
        user_id: UserId,
        presence: PresenceStatus,
        sender_hint: PeerHint,
        voice_state: Option<VoiceParticipantState>,
        space_peers: Vec<(SpaceId, Vec<PeerHint>)>,
    },
    /// Fetch a small content-addressed blob (legacy single-frame, <= 8 MiB).
    FetchBlob {
        hash: BlobHash,
    },
    /// Query metadata for a resumable 256 KiB chunked blob download.
    FetchBlobMeta {
        space_id: SpaceId,
        hash: BlobHash,
    },
    /// Fetch a single encrypted 256 KiB chunk of a blob.
    FetchBlobChunk {
        space_id: SpaceId,
        hash: BlobHash,
        chunk_index: u32,
        chunk_size: u32,
    },
    /// Ephemeral typing indicator for a text channel.
    TypingSignal {
        space_id: SpaceId,
        channel_id: ChannelId,
        user_id: UserId,
        typing_style: Option<String>,
        custom_typing_text: Option<String>,
    },
    /// Broadcast voice channel join/leave/mute/screen-share status immediately.
    VoicePresence(VoiceParticipantState),
    /// Opt-in "Watch Stream" / "Stop Watching" subscription sent to broadcaster.
    WatchStream {
        space_id: SpaceId,
        channel_id: ChannelId,
        broadcaster: UserId,
        viewer: UserId,
        viewer_hint: PeerHint,
        watch: bool,
    },
    /// Ask broadcaster to emit an immediate keyframe (e.g. after packet drop or join).
    RequestKeyframe {
        space_id: SpaceId,
        broadcaster: UserId,
    },
    /// 2-hop peer-relay tree assignment sent by broadcaster to Tier-1 viewers.
    RelayTreeAssign {
        space_id: SpaceId,
        broadcaster: UserId,
        forward_to: Vec<PeerHint>,
    },
    /// Opens a persistent ordered video stream carrying sequential `VideoStreamFrame`s!
    VideoStreamInit {
        space_id: SpaceId,
        broadcaster: UserId,
        hop_count: u8,
        #[serde(default)]
        is_webcam: bool,
    },
    /// Broadcast a global soundboard clip or personalized entrance sound trigger to voice peers.
    SoundboardPlayed {
        space_id: SpaceId,
        channel_id: ChannelId,
        user_id: UserId,
        clip_id: String,
        clip_name: String,
        emoji: String,
        blob_hash: Option<BlobHash>,
        volume_pct: u16,
        is_entrance: bool,
    },
    /// Encrypted stereo Opus screen-share audio frame.
    StreamAudioFrame {
        space_id: SpaceId,
        broadcaster: UserId,
        hop_count: u8,
        envelope: EncryptedEnvelope,
    },
    /// Fallback reliable voice packet when QUIC datagram exceeds path MTU.
    VoiceFallback {
        space_id: SpaceId,
        envelope: EncryptedEnvelope,
    },
}

/// Frame sent sequentially over a persistent ordered `VideoStreamInit` QUIC unidirectional stream.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoStreamFrame {
    pub envelope: EncryptedEnvelope,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum WireResponse {
    Ack,
    SyncDelta {
        space_id: SpaceId,
        missing_events: Vec<EncryptedEnvelope>,
        responder_known_ids: Vec<EventId>,
        responder_hint: PeerHint,
        known_peers: Vec<PeerHint>,
    },
    BlobData {
        hash: BlobHash,
        data: Option<Vec<u8>>,
    },
    BlobMeta {
        hash: BlobHash,
        total_bytes: Option<u64>,
        chunk_size: u32,
        total_chunks: u32,
    },
    BlobChunk {
        hash: BlobHash,
        chunk_index: u32,
        chunk_blake3: [u8; 32],
        envelope: Option<EncryptedEnvelope>,
    },
    Error(String),
}

/// Compact binary envelope carried inside Iroh QUIC unreliable datagrams (<200 bytes for 20ms Opus!).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceDatagramEnvelope {
    pub space_id: SpaceId,
    pub envelope: EncryptedEnvelope,
}

/// Binary Postcard length-prefixed framing (10–20x smaller and 50x faster than JSON byte arrays!).
pub async fn write_frame<W, T>(writer: &mut W, msg: &T) -> anyhow::Result<()>
where
    W: AsyncWrite + Unpin,
    T: Serialize,
{
    let payload = postcard::to_stdvec(msg)?;
    if payload.len() > MAX_FRAME_BYTES {
        anyhow::bail!("frame exceeds max size ({} bytes)", payload.len());
    }
    let len = (payload.len() as u32).to_be_bytes();
    writer.write_all(&len).await?;
    writer.write_all(&payload).await?;
    Ok(())
}

pub async fn read_frame<R, T>(reader: &mut R) -> anyhow::Result<T>
where
    R: AsyncRead + Unpin,
    T: for<'de> Deserialize<'de>,
{
    let mut len_buf = [0u8; 4];
    reader.read_exact(&mut len_buf).await?;
    let len = u32::from_be_bytes(len_buf) as usize;
    if len > MAX_FRAME_BYTES {
        anyhow::bail!("incoming frame too large ({len} bytes)");
    }
    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf).await?;
    let msg = postcard::from_bytes(&buf)?;
    Ok(msg)
}
