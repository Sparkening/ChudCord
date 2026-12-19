use chudcord_core::{
    crypto::EncryptedEnvelope,
    events::EventId,
    identity::UserId,
    model::{BlobHash, ChannelId, PeerHint, SpaceId},
};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

pub const CHUDCORD_SYNC_ALPN: &[u8] = b"/chudcord/sync/1";
pub const MAX_FRAME_BYTES: usize = 16 * 1024 * 1024; // 16 MiB

/// Live ephemeral state of a participant sitting in a Voice Channel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceParticipantState {
    pub space_id: SpaceId,
    pub channel_id: Option<ChannelId>,
    pub user_id: UserId,
    pub muted: bool,
    pub deafened: bool,
    pub sharing_screen: bool,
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
    /// Two-way anti-entropy frontier sync: advertise known event IDs, receive missing ones.
    SyncFrontier {
        space_id: SpaceId,
        known_event_ids: Vec<EventId>,
        sender_hint: PeerHint,
    },
    /// Fetch a content-addressed blob (avatar, banner, or file attachment).
    FetchBlob {
        hash: BlobHash,
    },
    /// Ephemeral typing indicator for a text channel.
    TypingSignal {
        space_id: SpaceId,
        channel_id: ChannelId,
        user_id: UserId,
    },
    /// Broadcast voice channel join/leave/mute/screen-share status.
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
    /// 2-hop peer-relay tree assignment sent by broadcaster to Tier-1 viewers.
    RelayTreeAssign {
        space_id: SpaceId,
        broadcaster: UserId,
        forward_to: Vec<PeerHint>,
    },
    /// Encrypted H.264 VideoPacket pushed over unidirectional stream (supports 2-hop relay!).
    VideoFrame {
        space_id: SpaceId,
        broadcaster: UserId,
        hop_count: u8,
        envelope: EncryptedEnvelope,
    },
    /// Encrypted stereo Opus screen-share audio pushed alongside VideoFrame.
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum WireResponse {
    Ack,
    SyncDelta {
        space_id: SpaceId,
        missing_events: Vec<EncryptedEnvelope>,
        responder_known_ids: Vec<EventId>,
        responder_hint: PeerHint,
    },
    BlobData {
        hash: BlobHash,
        data: Option<Vec<u8>>,
    },
    Error(String),
}

/// Compact envelope carried inside Iroh QUIC unreliable datagrams for <20ms Opus voice.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceDatagramEnvelope {
    pub space_id: SpaceId,
    pub envelope: EncryptedEnvelope,
}

pub async fn write_frame<W, T>(writer: &mut W, msg: &T) -> anyhow::Result<()>
where
    W: AsyncWrite + Unpin,
    T: Serialize,
{
    let payload = serde_json::to_vec(msg)?;
    if payload.len() > MAX_FRAME_BYTES {
        anyhow::bail!("frame exceeds max size ({} bytes)", payload.len());
    }
    let len = (payload.len() as u32).to_be_bytes();
    writer.write_all(&len).await?;
    writer.write_all(&payload).await?;
    writer.flush().await?;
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
    let msg = serde_json::from_slice(&buf)?;
    Ok(msg)
}
