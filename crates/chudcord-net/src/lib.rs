pub mod protocol;
pub mod relay_tree;

use std::collections::HashMap;
use std::net::SocketAddr;
use std::str::FromStr;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use chudcord_core::{
    crypto::{derive_dm_key, open_sealed_space_key, EncryptedEnvelope},
    events::{EventPayload, SyncEvent},
    identity::{LocalIdentity, UserId},
    model::{
        BlobHash, BlobTransferRecord, BlobTransferState, ChannelId, PeerHint, PresenceStatus,
        SpaceId, UserProfile,
    },
};
use chudcord_media::{
    DecodedVideoFrame, StreamAudioPacket, TileVideoDecoder, VideoPacket, VoiceEngine, VoicePacket,
};
use chudcord_storage::blobs::{chunk_count, DEFAULT_CHUNK_SIZE};
use chudcord_storage::{BlobStore, Database};
use iroh::{endpoint::presets, Endpoint, EndpointAddr, EndpointId, RelayMode, RelayUrl, SecretKey};
use tokio::sync::{broadcast, mpsc, Mutex as AsyncMutex};
use tracing::{debug, info, warn};

pub use protocol::VoiceParticipantState;
use protocol::{
    read_frame, write_frame, VideoStreamFrame, VoiceDatagramEnvelope, WireRequest, WireResponse,
    CHUDCORD_SYNC_ALPN,
};
use relay_tree::RelayTreeManager;

const PEER_LIVENESS_TIMEOUT: Duration = Duration::from_secs(18);

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct BlobProgressEvent {
    pub hash: BlobHash,
    pub space_id: Option<SpaceId>,
    pub filename: String,
    pub bytes_transferred: u64,
    pub total_bytes: u64,
    pub speed_bps: u64,
    pub completed_chunks: u32,
    pub total_chunks: u32,
    pub state: BlobTransferState,
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
pub enum NetEvent {
    NodeOnline {
        endpoint_id: String,
        relay_url: Option<String>,
    },
    SpaceSynced {
        space_id: SpaceId,
        new_events: usize,
        latest_message_preview: Option<(ChannelId, UserId, String)>,
    },
    DmHandshakeReceived {
        dm_space_id: SpaceId,
        peer_user_id: UserId,
        peer_name: String,
    },
    GroupDmInvited {
        space_id: SpaceId,
        name: String,
        inviter_user_id: UserId,
    },
    BlobFetched {
        hash: BlobHash,
    },
    BlobProgress(BlobProgressEvent),
    TypingReceived {
        space_id: SpaceId,
        channel_id: ChannelId,
        user_id: UserId,
        typing_style: Option<String>,
        custom_typing_text: Option<String>,
    },
    PeerPresenceUpdated {
        user_id: UserId,
        presence: PresenceStatus,
    },
    VoicePresenceUpdated(VoiceParticipantState),
    VoicePacketReceived(VoicePacket),
    /// Raw compressed Tile-Delta packet received directly from QUIC (forwarded binary to WebView!).
    VideoPacketReady {
        packet: VideoPacket,
        hop_count: u8,
    },
    /// Decoded on a dedicated background worker thread (`Arc<Vec<u8>>`), NEVER blocking the UI thread!
    DecodedVideoFrameReady {
        frame: DecodedVideoFrame,
        hop_count: u8,
    },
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
    StreamKeyframeRequested,
    RelayViewerCountChanged {
        viewer_count: usize,
        is_relay_tree_active: bool,
    },
    PeerError {
        context: String,
        error: String,
    },
}

struct PeerLivenessEntry {
    presence: PresenceStatus,
    last_seen: Instant,
    hint: PeerHint,
}

struct DecodeJob {
    space_id: SpaceId,
    packet: VideoPacket,
    hop_count: u8,
    broadcaster_hint: Option<PeerHint>,
}

/// Cloneable handle to the live Iroh 1.x QUIC P2P node:
/// - Binary Postcard framing
/// - Direct QUIC->WASAPI voice delivery (bypasses UI render loop!)
/// - Persistent ordered per-viewer video streams with 2-frame backpressure + background multi-core decoder
/// - Full-mesh Peer Exchange (PEX) + 5s Presence Heartbeats + 1-way E2EE DM Handshakes
#[derive(Clone)]
pub struct NetNode {
    endpoint: Endpoint,
    identity: Arc<LocalIdentity>,
    db: Database,
    blobs: BlobStore,
    voice_sink: Arc<RwLock<Option<Arc<VoiceEngine>>>>,
    my_presence: Arc<RwLock<PresenceStatus>>,
    my_voice_state: Arc<RwLock<Option<VoiceParticipantState>>>,
    online_peers: Arc<Mutex<HashMap<UserId, PeerLivenessEntry>>>,
    relay_only_ip_privacy: Arc<RwLock<bool>>,
    events_tx: broadcast::Sender<NetEvent>,
    peer_conns: Arc<AsyncMutex<HashMap<String, iroh::endpoint::Connection>>>,
    /// Persistent ordered video sender channels keyed by `(peer_endpoint_id, space_id, hop_count, is_webcam)`.
    video_senders: Arc<Mutex<HashMap<(String, String, u8, bool), mpsc::Sender<EncryptedEnvelope>>>>,
    broadcaster_tree: Arc<Mutex<RelayTreeManager>>,
    tier1_forward_targets: Arc<Mutex<HashMap<(SpaceId, UserId), Vec<PeerHint>>>>,
    video_decode_tx: mpsc::Sender<DecodeJob>,
    transfer_controls: Arc<Mutex<HashMap<String, Arc<AtomicU8>>>>,
    shutdown_tx: tokio::sync::watch::Sender<bool>,
}

impl std::fmt::Debug for NetNode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NetNode")
            .field("endpoint_id", &self.endpoint_id_string())
            .finish()
    }
}

impl NetNode {
    pub async fn start(
        identity: &LocalIdentity,
        db: Database,
        blobs: BlobStore,
        relay_only_ip_privacy: bool,
    ) -> anyhow::Result<Self> {
        Self::start_with_relay_mode(
            identity,
            db,
            blobs,
            relay_only_ip_privacy,
            RelayMode::Default,
        )
        .await
    }

    pub async fn start_with_relay_mode(
        identity: &LocalIdentity,
        db: Database,
        blobs: BlobStore,
        relay_only_ip_privacy: bool,
        relay_mode: RelayMode,
    ) -> anyhow::Result<Self> {
        let secret_key = SecretKey::from_bytes(&identity.device_secret);
        let wait_for_relay = !matches!(relay_mode, RelayMode::Disabled);

        let endpoint = Endpoint::builder(presets::N0)
            .secret_key(secret_key)
            .relay_mode(relay_mode)
            .alpns(vec![CHUDCORD_SYNC_ALPN.to_vec()])
            .bind()
            .await?;

        let (events_tx, _) = broadcast::channel(1024);
        let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);
        // Bounded 3-frame video decode channel so slow consumers drop stale frames instead of lagging!
        let (video_decode_tx, mut video_decode_rx) = mpsc::channel::<DecodeJob>(3);

        let node = Self {
            endpoint,
            identity: Arc::new(identity.clone()),
            db,
            blobs,
            voice_sink: Arc::new(RwLock::new(None)),
            my_presence: Arc::new(RwLock::new(PresenceStatus::Online)),
            my_voice_state: Arc::new(RwLock::new(None)),
            online_peers: Arc::new(Mutex::new(HashMap::new())),
            relay_only_ip_privacy: Arc::new(RwLock::new(relay_only_ip_privacy)),
            events_tx: events_tx.clone(),
            peer_conns: Arc::new(AsyncMutex::new(HashMap::new())),
            video_senders: Arc::new(Mutex::new(HashMap::new())),
            broadcaster_tree: Arc::new(Mutex::new(RelayTreeManager::default())),
            tier1_forward_targets: Arc::new(Mutex::new(HashMap::new())),
            video_decode_tx,
            transfer_controls: Arc::new(Mutex::new(HashMap::new())),
            shutdown_tx,
        };

        // Dedicated background OS thread for multi-core SIMD video decoding (keeps UI 100% silky smooth!).
        let dec_node = node.clone();
        let rt_handle = tokio::runtime::Handle::current();
        std::thread::Builder::new()
            .name("chudcord-video-decoder".into())
            .spawn(move || {
                let mut decoders: HashMap<(UserId, bool), TileVideoDecoder> = HashMap::new();
                while let Some(job) = video_decode_rx.blocking_recv() {
                    let dec = decoders
                        .entry((job.packet.broadcaster, job.packet.is_webcam))
                        .or_insert_with(TileVideoDecoder::new);
                    match dec.decode_packet(&job.packet) {
                        Ok(frame) => {
                            let _ = events_tx.send(NetEvent::DecodedVideoFrameReady {
                                frame,
                                hop_count: job.hop_count,
                            });
                        }
                        Err(()) => {
                            // Missing keyframe or frame gap -> request immediate keyframe from broadcaster!
                            if let Some(hint) = job.broadcaster_hint {
                                let n = dec_node.clone();
                                let sid = job.space_id;
                                let b = job.packet.broadcaster;
                                rt_handle.spawn(async move {
                                    n.send_uni_to_peers(
                                        &[hint],
                                        WireRequest::RequestKeyframe {
                                            space_id: sid,
                                            broadcaster: b,
                                        },
                                    )
                                    .await;
                                });
                            }
                        }
                    }
                }
            })?;

        // Wait for home relay readiness and notify UI (skip 10s wait when RelayMode::Disabled for localhost).
        let online_node = node.clone();
        tokio::spawn(async move {
            if wait_for_relay {
                let _ = tokio::time::timeout(
                    Duration::from_secs(10),
                    online_node.endpoint.online(),
                )
                .await;
            }
            let hint = online_node.local_peer_hint();
            info!(
                endpoint_id = %hint.endpoint_id,
                relay = ?hint.relay_url,
                "ChudCord Iroh P2P node online"
            );
            let _ = online_node.events_tx.send(NetEvent::NodeOnline {
                endpoint_id: hint.endpoint_id,
                relay_url: hint.relay_url,
            });
            // Immediately trigger initial sync + heartbeat once node is ready!
            online_node.broadcast_heartbeat().await;
            online_node.sync_all_spaces().await;
        });

        // Accept incoming QUIC peer connections.
        let accept_node = node.clone();
        tokio::spawn(async move {
            accept_node.accept_loop().await;
        });

        // 5-second Mesh Heartbeat + Peer Exchange (PEX) + Liveness Pruner loop.
        let hb_node = node.clone();
        let mut hb_shutdown = shutdown_rx.clone();
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(5));
            interval.tick().await;
            loop {
                tokio::select! {
                    _ = hb_shutdown.changed() => {
                        if *hb_shutdown.borrow() {
                            break;
                        }
                    }
                    _ = interval.tick() => {
                        hb_node.broadcast_heartbeat().await;
                        hb_node.prune_stale_peers();
                    }
                }
            }
        });

        // 15-second Anti-Entropy Frontier Sync loop for offline catch-up.
        let sync_node = node.clone();
        let mut sync_shutdown = shutdown_rx;
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(15));
            interval.tick().await;
            loop {
                tokio::select! {
                    _ = sync_shutdown.changed() => {
                        if *sync_shutdown.borrow() {
                            break;
                        }
                    }
                    _ = interval.tick() => {
                        sync_node.sync_all_spaces().await;
                    }
                }
            }
        });

        Ok(node)
    }

    /// Gracefully stop background loops, drop cached QUIC connections, and close the Iroh endpoint.
    pub async fn shutdown(&self) {
        let _ = self.shutdown_tx.send(true);
        {
            let mut pool = self.peer_conns.lock().await;
            pool.clear();
        }
        if let Ok(mut senders) = self.video_senders.lock() {
            senders.clear();
        }
        self.endpoint.close().await;
    }

    /// Wire the live `VoiceEngine` directly into `NetNode` so incoming QUIC voice/stream-audio packets
    /// hit the WASAPI audio mixer immediately (<1ms) without waiting on the GUI thread!
    pub fn attach_voice_engine(&self, engine: Arc<VoiceEngine>) {
        if let Ok(mut guard) = self.voice_sink.write() {
            *guard = Some(engine);
        }
    }

    pub fn set_local_presence(&self, presence: PresenceStatus) {
        if let Ok(mut g) = self.my_presence.write() {
            *g = presence;
        }
    }

    pub fn set_local_voice_state(&self, state: Option<VoiceParticipantState>) {
        if let Ok(mut g) = self.my_voice_state.write() {
            *g = state;
        }
    }

    /// Snapshot of currently online peers (`UserId -> PresenceStatus`) verified by recent heartbeats.
    pub fn live_peer_presences(&self) -> HashMap<UserId, PresenceStatus> {
        let Ok(map) = self.online_peers.lock() else {
            return HashMap::new();
        };
        map.iter()
            .filter(|(_, entry)| entry.last_seen.elapsed() < PEER_LIVENESS_TIMEOUT)
            .map(|(uid, entry)| {
                let shown = if entry.presence == PresenceStatus::Invisible {
                    PresenceStatus::Offline
                } else {
                    entry.presence
                };
                (*uid, shown)
            })
            .collect()
    }

    pub fn peer_hint_for_user(&self, user_id: UserId) -> Option<PeerHint> {
        self.online_peers
            .lock()
            .ok()
            .and_then(|m| m.get(&user_id).map(|e| e.hint.clone()))
    }

    pub fn subscribe(&self) -> broadcast::Receiver<NetEvent> {
        self.events_tx.subscribe()
    }

    pub fn endpoint_id_string(&self) -> String {
        self.endpoint.id().to_string()
    }

    pub fn set_relay_only_ip_privacy(&self, enabled: bool) {
        if let Ok(mut guard) = self.relay_only_ip_privacy.write() {
            *guard = enabled;
        }
    }

    pub fn is_relay_only_ip_privacy(&self) -> bool {
        self.relay_only_ip_privacy
            .read()
            .map(|g| *g)
            .unwrap_or(false)
    }

    pub fn local_peer_hint(&self) -> PeerHint {
        let addr = self.endpoint.addr();
        let relay_only = self.is_relay_only_ip_privacy();
        let relay_url = addr.relay_urls().next().map(|u| u.to_string());
        let direct_addrs = if relay_only {
            Vec::new()
        } else {
            addr.ip_addrs().map(|sa| sa.to_string()).collect()
        };
        PeerHint {
            endpoint_id: addr.id.to_string(),
            relay_url,
            direct_addrs,
        }
    }

    fn peer_hint_to_endpoint_addr(&self, hint: &PeerHint) -> anyhow::Result<EndpointAddr> {
        let id = EndpointId::from_str(&hint.endpoint_id)?;
        let mut addr = EndpointAddr::new(id);
        if let Some(ref r) = hint.relay_url {
            if let Ok(url) = RelayUrl::from_str(r) {
                addr = addr.with_relay_url(url);
            }
        }
        if !self.is_relay_only_ip_privacy() {
            for raw_ip in &hint.direct_addrs {
                if let Ok(sa) = raw_ip.parse::<SocketAddr>() {
                    addr = addr.with_ip_addr(sa);
                }
            }
        }
        Ok(addr)
    }

    async fn get_or_connect(&self, peer: &PeerHint) -> anyhow::Result<iroh::endpoint::Connection> {
        {
            let pool = self.peer_conns.lock().await;
            if let Some(conn) = pool.get(&peer.endpoint_id) {
                if conn.close_reason().is_none() {
                    return Ok(conn.clone());
                }
            }
        }
        let addr = self.peer_hint_to_endpoint_addr(peer)?;
        let conn = tokio::time::timeout(
            Duration::from_secs(8),
            self.endpoint.connect(addr, CHUDCORD_SYNC_ALPN),
        )
        .await??;

        self.spawn_connection_readers(conn.clone());

        let mut pool = self.peer_conns.lock().await;
        pool.insert(peer.endpoint_id.clone(), conn.clone());
        Ok(conn)
    }

    /// Broadcast 5s Mesh Heartbeat + Peer Exchange (PEX) across all unique known peers.
    pub async fn broadcast_heartbeat(&self) {
        let spaces = match self.db.list_spaces() {
            Ok(s) => s,
            Err(_) => return,
        };
        let my_id = self.endpoint_id_string();
        let my_hint = self.local_peer_hint();
        let mut space_peers = Vec::new();
        let mut unique_targets: HashMap<String, PeerHint> = HashMap::new();

        for sp in &spaces {
            let mut hints = self.db.list_peer_hints(&sp.id).unwrap_or_default();
            for h in &hints {
                if h.endpoint_id != my_id {
                    unique_targets.insert(h.endpoint_id.clone(), h.clone());
                }
            }
            if !hints.iter().any(|h| h.endpoint_id == my_id) {
                hints.push(my_hint.clone());
            }
            space_peers.push((sp.id.clone(), hints));
        }

        if unique_targets.is_empty() {
            return;
        }

        let presence = self
            .my_presence
            .read()
            .map(|p| *p)
            .unwrap_or(PresenceStatus::Online);
        let voice_state = self.my_voice_state.read().ok().and_then(|v| v.clone());

        let req = WireRequest::MeshHeartbeat {
            user_id: self.identity.user_id(),
            presence,
            sender_hint: my_hint,
            voice_state,
            space_peers,
        };
        let targets: Vec<PeerHint> = unique_targets.into_values().collect();
        self.send_uni_to_peers(&targets, req).await;
    }

    fn prune_stale_peers(&self) {
        let mut timed_out_users = Vec::new();
        if let Ok(mut map) = self.online_peers.lock() {
            map.retain(|uid, entry| {
                if entry.last_seen.elapsed() >= PEER_LIVENESS_TIMEOUT {
                    timed_out_users.push((*uid, entry.hint.clone()));
                    false
                } else {
                    true
                }
            });
        }
        for (uid, hint) in timed_out_users {
            let _ = self.events_tx.send(NetEvent::PeerPresenceUpdated {
                user_id: uid,
                presence: PresenceStatus::Offline,
            });
            // Clear any stuck ghost voice/screen-share state for disconnected peer!
            let _ = self.events_tx.send(NetEvent::VoicePresenceUpdated(
                VoiceParticipantState {
                    space_id: SpaceId(String::new()),
                    channel_id: None,
                    user_id: uid,
                    muted: false,
                    deafened: false,
                    sharing_screen: false,
                    camera_on: false,
                    stream_title: None,
                    peer_hint: hint,
                },
            ));
        }
    }

    /// Initiate an automatic 1:1 E2EE Direct Message with a friend or Server member!
    pub async fn send_dm_handshake(
        &self,
        dm_space_id: SpaceId,
        my_profile: UserProfile,
        target_hint: PeerHint,
    ) {
        let req = WireRequest::DmHandshake {
            dm_space_id,
            initiator_cert: self.identity.certificate.clone(),
            initiator_profile: my_profile,
            initiator_hint: self.local_peer_hint(),
        };
        self.send_uni_to_peers(&[target_hint], req).await;
    }

    /// Invite a peer into an encrypted multi-member Group DM with a sealed SpaceKey.
    pub async fn send_group_dm_invite(
        &self,
        space_id: SpaceId,
        name: String,
        sealed_space_key: EncryptedEnvelope,
        my_profile: UserProfile,
        peer_hints: Vec<PeerHint>,
        target_hint: PeerHint,
    ) {
        let req = WireRequest::GroupDmInvite {
            space_id,
            name,
            sealed_space_key,
            initiator_cert: self.identity.certificate.clone(),
            initiator_profile: my_profile,
            initiator_hint: self.local_peer_hint(),
            peer_hints,
        };
        self.send_uni_to_peers(&[target_hint], req).await;
    }

    /// Send an encrypted Opus voice packet via binary Postcard QUIC unreliable datagrams (<200 bytes!).
    pub async fn send_voice_packet(
        &self,
        space_id: &SpaceId,
        peers: &[PeerHint],
        packet: &VoicePacket,
    ) {
        let Ok(Some(key)) = self.db.get_latest_space_key(space_id) else {
            return;
        };
        let Ok(pt) = postcard::to_stdvec(packet) else {
            return;
        };
        let Ok(env) = key.encrypt(&pt) else {
            return;
        };
        let dgram = VoiceDatagramEnvelope {
            space_id: space_id.clone(),
            envelope: env.clone(),
        };
        let Ok(dgram_bytes) = postcard::to_stdvec(&dgram) else {
            return;
        };
        let my_id = self.endpoint_id_string();

        for peer in peers {
            if peer.endpoint_id == my_id {
                continue;
            }
            let node = self.clone();
            let peer = peer.clone();
            let dgram_bytes = dgram_bytes.clone();
            let env = env.clone();
            let sid = space_id.clone();
            tokio::spawn(async move {
                if let Ok(conn) = node.get_or_connect(&peer).await {
                    if conn.send_datagram(dgram_bytes.into()).is_err() {
                        if let Ok(mut send) = conn.open_uni().await {
                            let req = WireRequest::VoiceFallback {
                                space_id: sid,
                                envelope: env,
                            };
                            let _ = write_frame(&mut send, &req).await;
                            let _ = send.finish();
                        }
                    }
                }
            });
        }
    }

    /// Broadcast a video packet over persistent ordered per-viewer QUIC streams with 2-frame backpressure!
    pub async fn broadcast_video_packet(&self, space_id: &SpaceId, packet: &VideoPacket) {
        let targets = self
            .broadcaster_tree
            .lock()
            .map(|t| t.compute_topology().direct_tier1)
            .unwrap_or_default();
        if targets.is_empty() {
            return;
        }
        let Ok(Some(key)) = self.db.get_latest_space_key(space_id) else {
            return;
        };
        let Ok(pt) = postcard::to_stdvec(packet) else {
            return;
        };
        let Ok(env) = key.encrypt(&pt) else {
            return;
        };
        self.enqueue_ordered_video(&targets, space_id, packet.broadcaster, 1, false, env);
    }

    /// Broadcast a webcam video packet over persistent ordered QUIC streams to voice peers.
    pub async fn broadcast_camera_packet(
        &self,
        space_id: &SpaceId,
        peers: &[PeerHint],
        packet: &VideoPacket,
    ) {
        if peers.is_empty() {
            return;
        }
        let Ok(Some(key)) = self.db.get_latest_space_key(space_id) else {
            return;
        };
        let Ok(pt) = postcard::to_stdvec(packet) else {
            return;
        };
        let Ok(env) = key.encrypt(&pt) else {
            return;
        };
        self.enqueue_ordered_video(peers, space_id, packet.broadcaster, 1, true, env);
    }

    /// Notify voice peers that a soundboard clip or personalized entrance sound was played.
    #[allow(clippy::too_many_arguments)]
    pub async fn broadcast_soundboard_played(
        &self,
        space_id: SpaceId,
        channel_id: ChannelId,
        clip_id: String,
        clip_name: String,
        emoji: String,
        blob_hash: Option<BlobHash>,
        volume_pct: u16,
        is_entrance: bool,
    ) {
        let hints = self.db.list_peer_hints(&space_id).unwrap_or_default();
        self.send_uni_to_peers(
            &hints,
            WireRequest::SoundboardPlayed {
                space_id,
                channel_id,
                user_id: self.identity.user_id(),
                clip_id,
                clip_name,
                emoji,
                blob_hash,
                volume_pct,
                is_entrance,
            },
        )
        .await;
    }

    /// Enqueue an encrypted video frame onto each viewer's dedicated ordered QUIC stream worker.
    /// If a viewer's 2-frame buffer is full (network congestion), drops the frame and triggers a keyframe
    /// so video NEVER lags behind real-time and NEVER corrupts delta ordering!
    fn enqueue_ordered_video(
        &self,
        targets: &[PeerHint],
        space_id: &SpaceId,
        broadcaster: UserId,
        hop_count: u8,
        is_webcam: bool,
        envelope: EncryptedEnvelope,
    ) {
        let my_id = self.endpoint_id_string();
        for peer in targets {
            if peer.endpoint_id == my_id {
                continue;
            }
            let key = (peer.endpoint_id.clone(), space_id.0.clone(), hop_count, is_webcam);
            let tx = {
                let mut map = self.video_senders.lock().unwrap();
                if let Some(existing) = map.get(&key) {
                    if !existing.is_closed() {
                        Some(existing.clone())
                    } else {
                        map.remove(&key);
                        None
                    }
                } else {
                    None
                }
                .unwrap_or_else(|| {
                    let (tx, rx) = mpsc::channel::<EncryptedEnvelope>(2);
                    map.insert(key.clone(), tx.clone());
                    self.spawn_ordered_video_worker(
                        peer.clone(),
                        space_id.clone(),
                        broadcaster,
                        hop_count,
                        is_webcam,
                        key,
                        rx,
                    );
                    tx
                })
            };

            if tx.try_send(envelope.clone()).is_err() {
                // Viewer link saturated -> drop frame instead of queuing latency, and schedule fresh keyframe!
                let _ = self.events_tx.send(NetEvent::StreamKeyframeRequested);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn spawn_ordered_video_worker(
        &self,
        peer: PeerHint,
        space_id: SpaceId,
        broadcaster: UserId,
        hop_count: u8,
        is_webcam: bool,
        map_key: (String, String, u8, bool),
        mut rx: mpsc::Receiver<EncryptedEnvelope>,
    ) {
        let node = self.clone();
        tokio::spawn(async move {
            let Ok(conn) = node.get_or_connect(&peer).await else {
                if let Ok(mut map) = node.video_senders.lock() {
                    map.remove(&map_key);
                }
                return;
            };
            let Ok(mut send) = conn.open_uni().await else {
                if let Ok(mut map) = node.video_senders.lock() {
                    map.remove(&map_key);
                }
                return;
            };
            let init = WireRequest::VideoStreamInit {
                space_id,
                broadcaster,
                hop_count,
                is_webcam,
            };
            if write_frame(&mut send, &init).await.is_err() {
                if let Ok(mut map) = node.video_senders.lock() {
                    map.remove(&map_key);
                }
                return;
            }
            // Stream sequential frames in strict order over this persistent QUIC stream!
            while let Some(envelope) = rx.recv().await {
                let frame = VideoStreamFrame { envelope };
                if write_frame(&mut send, &frame).await.is_err() {
                    break;
                }
            }
            let _ = send.finish();
            if let Ok(mut map) = node.video_senders.lock() {
                map.remove(&map_key);
            }
        });
    }

    /// Broadcast stereo Opus screen-share audio to opt-in Tier-1 viewers.
    pub async fn broadcast_stream_audio(&self, space_id: &SpaceId, packet: &StreamAudioPacket) {
        let targets = self
            .broadcaster_tree
            .lock()
            .map(|t| t.compute_topology().direct_tier1)
            .unwrap_or_default();
        if targets.is_empty() {
            return;
        }
        let Ok(Some(key)) = self.db.get_latest_space_key(space_id) else {
            return;
        };
        let Ok(pt) = postcard::to_stdvec(packet) else {
            return;
        };
        let Ok(env) = key.encrypt(&pt) else {
            return;
        };
        self.send_uni_to_peers(
            &targets,
            WireRequest::StreamAudioFrame {
                space_id: space_id.clone(),
                broadcaster: packet.broadcaster,
                hop_count: 1,
                envelope: env,
            },
        )
        .await;
    }

    pub fn clear_broadcaster_viewers(&self) {
        if let Ok(mut tree) = self.broadcaster_tree.lock() {
            tree.clear();
        }
        if let Ok(mut senders) = self.video_senders.lock() {
            senders.clear();
        }
        let _ = self.events_tx.send(NetEvent::RelayViewerCountChanged {
            viewer_count: 0,
            is_relay_tree_active: false,
        });
    }

    pub async fn set_watch_stream(
        &self,
        space_id: SpaceId,
        channel_id: ChannelId,
        broadcaster: UserId,
        broadcaster_hint: PeerHint,
        watch: bool,
    ) {
        let req = WireRequest::WatchStream {
            space_id,
            channel_id,
            broadcaster,
            viewer: self.identity.user_id(),
            viewer_hint: self.local_peer_hint(),
            watch,
        };
        self.send_uni_to_peers(&[broadcaster_hint], req).await;
    }

    pub async fn broadcast_voice_presence(&self, state: VoiceParticipantState) {
        self.set_local_voice_state(if state.channel_id.is_some() {
            Some(state.clone())
        } else {
            None
        });
        let hints = self.db.list_peer_hints(&state.space_id).unwrap_or_default();
        self.send_uni_to_peers(&hints, WireRequest::VoicePresence(state))
            .await;
    }

    pub async fn broadcast_typing(&self, space_id: SpaceId, channel_id: ChannelId) {
        self.broadcast_typing_custom(space_id, channel_id, None, None)
            .await;
    }

    pub async fn broadcast_typing_custom(
        &self,
        space_id: SpaceId,
        channel_id: ChannelId,
        typing_style: Option<String>,
        custom_typing_text: Option<String>,
    ) {
        let hints = self.db.list_peer_hints(&space_id).unwrap_or_default();
        self.send_uni_to_peers(
            &hints,
            WireRequest::TypingSignal {
                space_id,
                channel_id,
                user_id: self.identity.user_id(),
                typing_style,
                custom_typing_text,
            },
        )
        .await;
    }

    async fn send_uni_to_peers(&self, peers: &[PeerHint], req: WireRequest) {
        let my_id = self.endpoint_id_string();
        for peer in peers {
            if peer.endpoint_id == my_id {
                continue;
            }
            let node = self.clone();
            let peer = peer.clone();
            let req = req.clone();
            tokio::spawn(async move {
                if let Ok(conn) = node.get_or_connect(&peer).await {
                    if let Ok(mut send) = conn.open_uni().await {
                        let _ = write_frame(&mut send, &req).await;
                        let _ = send.finish();
                    }
                }
            });
        }
    }

    pub async fn broadcast_event(
        &self,
        space_id: &SpaceId,
        event: &SyncEvent,
    ) -> anyhow::Result<()> {
        let key = match &event.payload {
            EventPayload::KeyEpochRotated { new_epoch, .. } => {
                match self.db.get_space_key(space_id, new_epoch.saturating_sub(1))? {
                    Some(k) => k,
                    None => match self.db.get_latest_space_key(space_id)? {
                        Some(k) => k,
                        None => return Ok(()),
                    },
                }
            }
            _ => match self.db.get_latest_space_key(space_id)? {
                Some(k) => k,
                None => return Ok(()),
            },
        };
        let plaintext = serde_json::to_vec(event)?;
        let envelope = key.encrypt(&plaintext)?;
        let hints = self.db.list_peer_hints(space_id)?;
        let my_id = self.endpoint_id_string();
        let sender_hint = self.local_peer_hint();

        for hint in hints {
            if hint.endpoint_id == my_id {
                continue;
            }
            let node = self.clone();
            let sid = space_id.clone();
            let env = envelope.clone();
            let sh = sender_hint.clone();
            tokio::spawn(async move {
                if let Err(e) = node.push_envelope_to_peer(&sid, env, &hint, sh).await {
                    debug!(peer = %hint.endpoint_id, error = %e, "live push failed (peer offline)");
                }
            });
        }
        Ok(())
    }

    async fn push_envelope_to_peer(
        &self,
        space_id: &SpaceId,
        envelope: EncryptedEnvelope,
        peer: &PeerHint,
        sender_hint: PeerHint,
    ) -> anyhow::Result<()> {
        let conn = self.get_or_connect(peer).await?;
        let (mut send, mut recv) = conn.open_bi().await?;
        let req = WireRequest::PushEvent {
            space_id: space_id.clone(),
            envelope,
            sender_hint,
        };
        write_frame(&mut send, &req).await?;
        let _ = send.finish();
        let _resp: WireResponse = read_frame(&mut recv).await?;
        Ok(())
    }

    pub async fn sync_space_with_peer(
        &self,
        space_id: &SpaceId,
        peer: &PeerHint,
    ) -> anyhow::Result<usize> {
        if peer.endpoint_id == self.endpoint_id_string() {
            return Ok(0);
        }
        let conn = self.get_or_connect(peer).await?;
        let (mut send, mut recv) = conn.open_bi().await?;

        let my_known = self.db.list_event_ids(space_id)?;
        let mut known_peers = self.db.list_peer_hints(space_id).unwrap_or_default();
        known_peers.push(self.local_peer_hint());

        let req = WireRequest::SyncFrontier {
            space_id: space_id.clone(),
            known_event_ids: my_known,
            sender_hint: self.local_peer_hint(),
            known_peers,
        };
        write_frame(&mut send, &req).await?;
        let _ = send.finish();

        let resp: WireResponse = read_frame(&mut recv).await?;
        match resp {
            WireResponse::SyncDelta {
                missing_events,
                responder_known_ids,
                responder_hint,
                known_peers: peer_pex,
                ..
            } => {
                let _ = self.db.upsert_peer_hint(space_id, &responder_hint);
                for h in peer_pex {
                    if h.endpoint_id != self.endpoint_id_string() {
                        let _ = self.db.upsert_peer_hint(space_id, &h);
                    }
                }
                let (applied, preview) = self.apply_encrypted_envelopes(space_id, missing_events)?;

                let to_push = self.db.load_events_not_in(space_id, &responder_known_ids)?;
                if !to_push.is_empty() {
                    if let Some(key) = self.db.get_latest_space_key(space_id)? {
                        let sender_hint = self.local_peer_hint();
                        for ev in to_push {
                            if let Ok(pt) = serde_json::to_vec(&ev) {
                                if let Ok(env) = key.encrypt(&pt) {
                                    let _ = self
                                        .push_envelope_to_peer(
                                            space_id,
                                            env,
                                            peer,
                                            sender_hint.clone(),
                                        )
                                        .await;
                                }
                            }
                        }
                    }
                }

                if applied > 0 {
                    let _ = self.events_tx.send(NetEvent::SpaceSynced {
                        space_id: space_id.clone(),
                        new_events: applied,
                        latest_message_preview: preview,
                    });
                }
                Ok(applied)
            }
            WireResponse::Error(err) => anyhow::bail!("peer sync error: {err}"),
            _ => Ok(0),
        }
    }

    pub async fn sync_all_spaces(&self) {
        let spaces = match self.db.list_spaces() {
            Ok(s) => s,
            Err(_) => return,
        };
        let my_id = self.endpoint_id_string();
        for space in spaces {
            let hints = self.db.list_peer_hints(&space.id).unwrap_or_default();
            for hint in hints {
                if hint.endpoint_id == my_id {
                    continue;
                }
                if let Err(e) = self.sync_space_with_peer(&space.id, &hint).await {
                    debug!(space = %space.id.0, peer = %hint.endpoint_id, error = %e, "background sync skipped");
                }
            }
        }
    }

    pub fn pause_blob_transfer(&self, hash: &BlobHash) {
        if let Ok(map) = self.transfer_controls.lock() {
            if let Some(ctrl) = map.get(&hash.0) {
                ctrl.store(1, Ordering::SeqCst);
            }
        }
    }

    pub fn cancel_blob_transfer(&self, hash: &BlobHash) {
        let mut signaled = false;
        if let Ok(map) = self.transfer_controls.lock() {
            if let Some(ctrl) = map.get(&hash.0) {
                ctrl.store(2, Ordering::SeqCst);
                signaled = true;
            }
        }
        if !signaled {
            self.blobs.remove_partial(hash);
            let _ = self.db.delete_blob_transfer(hash);
            let _ = self.events_tx.send(NetEvent::BlobProgress(BlobProgressEvent {
                hash: hash.clone(),
                space_id: None,
                filename: hash.0.clone(),
                bytes_transferred: 0,
                total_bytes: 0,
                speed_bps: 0,
                completed_chunks: 0,
                total_chunks: 0,
                state: BlobTransferState::Failed,
                error: Some("Cancelled".into()),
            }));
        }
    }

    fn emit_blob_progress(
        &self,
        hash: &BlobHash,
        space_id: Option<&SpaceId>,
        filename: &str,
        bytes_transferred: u64,
        total_bytes: u64,
        speed_bps: u64,
        completed_chunks: u32,
        total_chunks: u32,
        state: BlobTransferState,
        error: Option<String>,
    ) {
        let _ = self.events_tx.send(NetEvent::BlobProgress(BlobProgressEvent {
            hash: hash.clone(),
            space_id: space_id.cloned(),
            filename: filename.to_string(),
            bytes_transferred,
            total_bytes,
            speed_bps,
            completed_chunks,
            total_chunks,
            state,
            error,
        }));
    }

    /// Download a blob over encrypted 256 KiB BLAKE3-verified chunks with `.part` resume and progress events.
    pub async fn download_blob_resumable(
        &self,
        space_id: &SpaceId,
        hash: &BlobHash,
        filename: String,
        expected_size: Option<u64>,
    ) -> anyhow::Result<bool> {
        if self.blobs.exists(hash) {
            let total = self.blobs.blob_size(hash).unwrap_or(expected_size.unwrap_or(0));
            let tc = chunk_count(total, DEFAULT_CHUNK_SIZE);
            if self.db.get_blob_transfer(hash).ok().flatten().is_some() {
                let bm = vec![0xFFu8; (tc as usize).div_ceil(8)];
                let _ = self.db.upsert_blob_transfer(
                    &BlobTransferRecord {
                        blob_hash: hash.clone(),
                        space_id: Some(space_id.clone()),
                        filename: filename.clone(),
                        total_bytes: total,
                        chunk_size: DEFAULT_CHUNK_SIZE as u32,
                        total_chunks: tc,
                        completed_chunks: tc,
                        state: BlobTransferState::Completed,
                        updated_at_ms: now_ms(),
                    },
                    &bm,
                );
            }
            self.emit_blob_progress(
                hash,
                Some(space_id),
                &filename,
                total,
                total,
                0,
                tc,
                tc,
                BlobTransferState::Completed,
                None,
            );
            let _ = self.events_tx.send(NetEvent::BlobFetched { hash: hash.clone() });
            return Ok(true);
        }

        let hints = self.db.list_peer_hints(space_id)?;
        let my_id = self.endpoint_id_string();
        let mut providers: Vec<PeerHint> = Vec::new();
        let mut meta: Option<(u64, u32, u32)> = None;

        for hint in hints {
            if hint.endpoint_id == my_id {
                continue;
            }
            if let Ok(conn) = self.get_or_connect(&hint).await {
                if let Ok((mut send, mut recv)) = conn.open_bi().await {
                    let req = WireRequest::FetchBlobMeta {
                        space_id: space_id.clone(),
                        hash: hash.clone(),
                    };
                    if write_frame(&mut send, &req).await.is_ok() {
                        let _ = send.finish();
                        if let Ok(Ok(WireResponse::BlobMeta {
                            total_bytes: Some(sz),
                            chunk_size,
                            total_chunks,
                            ..
                        })) = tokio::time::timeout(
                            Duration::from_secs(6),
                            read_frame::<_, WireResponse>(&mut recv),
                        )
                        .await
                        {
                            if let Some(exp) = expected_size {
                                if exp != sz {
                                    continue;
                                }
                            }
                            if meta.is_none() {
                                meta = Some((sz, chunk_size.max(1024), total_chunks));
                            }
                            providers.push(hint);
                        }
                    }
                }
            }
        }

        let Some((total_bytes, chunk_size, total_chunks)) = meta else {
            return Ok(false);
        };
        if providers.is_empty() {
            return Ok(false);
        }

        // Prevent duplicate concurrent downloads for the same blob hash.
        let ctrl = Arc::new(AtomicU8::new(0));
        {
            let mut map = self.transfer_controls.lock().unwrap();
            if let Some(existing) = map.get(&hash.0) {
                if existing.load(Ordering::SeqCst) == 0 {
                    return Ok(false);
                }
            }
            map.insert(hash.0.clone(), Arc::clone(&ctrl));
        }

        struct Cleanup<'a> {
            map: &'a Arc<Mutex<HashMap<String, Arc<AtomicU8>>>>,
            key: String,
        }
        impl Drop for Cleanup<'_> {
            fn drop(&mut self) {
                if let Ok(mut m) = self.map.lock() {
                    m.remove(&self.key);
                }
            }
        }
        let _cleanup = Cleanup {
            map: &self.transfer_controls,
            key: hash.0.clone(),
        };

        let bitmap_len = (total_chunks as usize).div_ceil(8);
        let (mut bitmap, mut completed_chunks) = match self.db.get_blob_transfer(hash)? {
            Some((rec, saved_bm))
                if self.blobs.partial_path(hash).is_file()
                    && rec.total_bytes == total_bytes
                    && rec.chunk_size == chunk_size
                    && saved_bm.len() == bitmap_len =>
            {
                let done = (0..total_chunks)
                    .filter(|&i| (saved_bm[(i / 8) as usize] & (1 << (i % 8))) != 0)
                    .count() as u32;
                (saved_bm, done)
            }
            _ => {
                self.blobs.remove_partial(hash);
                (vec![0u8; bitmap_len], 0u32)
            }
        };

        let chunk_bytes_len = |idx: u32| -> u64 {
            let start = (idx as u64) * (chunk_size as u64);
            if start >= total_bytes {
                0
            } else {
                (total_bytes - start).min(chunk_size as u64)
            }
        };

        let mut bytes_transferred: u64 = (0..total_chunks)
            .filter(|&i| (bitmap[(i / 8) as usize] & (1 << (i % 8))) != 0)
            .map(chunk_bytes_len)
            .sum();

        let _ = self.db.upsert_blob_transfer(
            &BlobTransferRecord {
                blob_hash: hash.clone(),
                space_id: Some(space_id.clone()),
                filename: filename.clone(),
                total_bytes,
                chunk_size,
                total_chunks,
                completed_chunks,
                state: BlobTransferState::InProgress,
                updated_at_ms: now_ms(),
            },
            &bitmap,
        );
        self.emit_blob_progress(
            hash,
            Some(space_id),
            &filename,
            bytes_transferred,
            total_bytes,
            0,
            completed_chunks,
            total_chunks,
            BlobTransferState::InProgress,
            None,
        );

        let started_at = Instant::now();
        let initial_bytes = bytes_transferred;
        let mut last_emit = Instant::now();
        let mut provider_idx = 0usize;

        for chunk_index in 0..total_chunks {
            let byte_i = (chunk_index / 8) as usize;
            let bit_mask = 1u8 << (chunk_index % 8);
            if (bitmap[byte_i] & bit_mask) != 0 {
                continue;
            }

            let flag = ctrl.load(Ordering::SeqCst);
            if flag == 1 {
                let _ = self.db.upsert_blob_transfer(
                    &BlobTransferRecord {
                        blob_hash: hash.clone(),
                        space_id: Some(space_id.clone()),
                        filename: filename.clone(),
                        total_bytes,
                        chunk_size,
                        total_chunks,
                        completed_chunks,
                        state: BlobTransferState::Paused,
                        updated_at_ms: now_ms(),
                    },
                    &bitmap,
                );
                self.emit_blob_progress(
                    hash,
                    Some(space_id),
                    &filename,
                    bytes_transferred,
                    total_bytes,
                    0,
                    completed_chunks,
                    total_chunks,
                    BlobTransferState::Paused,
                    None,
                );
                return Ok(false);
            }
            if flag == 2 {
                self.blobs.remove_partial(hash);
                let _ = self.db.delete_blob_transfer(hash);
                self.emit_blob_progress(
                    hash,
                    Some(space_id),
                    &filename,
                    0,
                    total_bytes,
                    0,
                    0,
                    total_chunks,
                    BlobTransferState::Failed,
                    Some("Cancelled".into()),
                );
                return Ok(false);
            }

            let mut received_chunk: Option<Vec<u8>> = None;
            for attempt in 0..providers.len() {
                let peer = &providers[(provider_idx + attempt) % providers.len()];
                let Ok(conn) = self.get_or_connect(peer).await else {
                    continue;
                };
                let Ok((mut send, mut recv)) = conn.open_bi().await else {
                    continue;
                };
                let req = WireRequest::FetchBlobChunk {
                    space_id: space_id.clone(),
                    hash: hash.clone(),
                    chunk_index,
                    chunk_size,
                };
                if write_frame(&mut send, &req).await.is_err() {
                    continue;
                }
                let _ = send.finish();
                let resp = match tokio::time::timeout(
                    Duration::from_secs(12),
                    read_frame::<_, WireResponse>(&mut recv),
                )
                .await
                {
                    Ok(Ok(r)) => r,
                    _ => continue,
                };
                if let WireResponse::BlobChunk {
                    chunk_blake3,
                    envelope: Some(env),
                    ..
                } = resp
                {
                    let Ok(Some(key)) = self.db.get_space_key(space_id, env.epoch) else {
                        continue;
                    };
                    let Ok(pt) = key.decrypt(&env) else {
                        continue;
                    };
                    let actual_chunk_hash = *blake3::hash(&pt).as_bytes();
                    if actual_chunk_hash != chunk_blake3 {
                        warn!(hash = %hash.0, chunk_index, "chunk BLAKE3 mismatch — rejecting tampered chunk");
                        continue;
                    }
                    provider_idx = (provider_idx + attempt) % providers.len();
                    received_chunk = Some(pt);
                    break;
                }
            }

            let Some(chunk_data) = received_chunk else {
                let _ = self.db.upsert_blob_transfer(
                    &BlobTransferRecord {
                        blob_hash: hash.clone(),
                        space_id: Some(space_id.clone()),
                        filename: filename.clone(),
                        total_bytes,
                        chunk_size,
                        total_chunks,
                        completed_chunks,
                        state: BlobTransferState::Paused,
                        updated_at_ms: now_ms(),
                    },
                    &bitmap,
                );
                self.emit_blob_progress(
                    hash,
                    Some(space_id),
                    &filename,
                    bytes_transferred,
                    total_bytes,
                    0,
                    completed_chunks,
                    total_chunks,
                    BlobTransferState::Paused,
                    Some("Peer disconnected — transfer paused and resumable".into()),
                );
                return Ok(false);
            };

            self.blobs
                .write_partial_chunk(hash, chunk_index, chunk_size as usize, &chunk_data)?;
            bitmap[byte_i] |= bit_mask;
            completed_chunks = completed_chunks.saturating_add(1);
            bytes_transferred = bytes_transferred.saturating_add(chunk_data.len() as u64);

            let elapsed = started_at.elapsed().as_secs_f64().max(0.001);
            let session_bytes = bytes_transferred.saturating_sub(initial_bytes);
            let speed_bps = (session_bytes as f64 / elapsed) as u64;

            if total_chunks <= 64
                || completed_chunks == total_chunks
                || completed_chunks % 4 == 0
                || last_emit.elapsed() >= Duration::from_millis(150)
            {
                let _ = self.db.upsert_blob_transfer(
                    &BlobTransferRecord {
                        blob_hash: hash.clone(),
                        space_id: Some(space_id.clone()),
                        filename: filename.clone(),
                        total_bytes,
                        chunk_size,
                        total_chunks,
                        completed_chunks,
                        state: BlobTransferState::InProgress,
                        updated_at_ms: now_ms(),
                    },
                    &bitmap,
                );
                self.emit_blob_progress(
                    hash,
                    Some(space_id),
                    &filename,
                    bytes_transferred,
                    total_bytes,
                    speed_bps,
                    completed_chunks,
                    total_chunks,
                    BlobTransferState::InProgress,
                    None,
                );
                last_emit = Instant::now();
            }
        }

        // Verify whole-file length and BLAKE3 digest before finalizing.
        match self.blobs.finalize_partial(hash, total_bytes) {
            Ok(_) => {
                let _ = self.db.upsert_blob_transfer(
                    &BlobTransferRecord {
                        blob_hash: hash.clone(),
                        space_id: Some(space_id.clone()),
                        filename: filename.clone(),
                        total_bytes,
                        chunk_size,
                        total_chunks,
                        completed_chunks: total_chunks,
                        state: BlobTransferState::Completed,
                        updated_at_ms: now_ms(),
                    },
                    &bitmap,
                );
                let elapsed = started_at.elapsed().as_secs_f64().max(0.001);
                let session_bytes = bytes_transferred.saturating_sub(initial_bytes);
                let speed_bps = (session_bytes as f64 / elapsed) as u64;
                self.emit_blob_progress(
                    hash,
                    Some(space_id),
                    &filename,
                    total_bytes,
                    total_bytes,
                    speed_bps,
                    total_chunks,
                    total_chunks,
                    BlobTransferState::Completed,
                    None,
                );
                let _ = self.events_tx.send(NetEvent::BlobFetched { hash: hash.clone() });
                Ok(true)
            }
            Err(e) => {
                let zero_bm = vec![0u8; bitmap_len];
                let _ = self.db.upsert_blob_transfer(
                    &BlobTransferRecord {
                        blob_hash: hash.clone(),
                        space_id: Some(space_id.clone()),
                        filename: filename.clone(),
                        total_bytes,
                        chunk_size,
                        total_chunks,
                        completed_chunks: 0,
                        state: BlobTransferState::Failed,
                        updated_at_ms: now_ms(),
                    },
                    &zero_bm,
                );
                self.emit_blob_progress(
                    hash,
                    Some(space_id),
                    &filename,
                    0,
                    total_bytes,
                    0,
                    0,
                    total_chunks,
                    BlobTransferState::Failed,
                    Some(e.to_string()),
                );
                Err(e.into())
            }
        }
    }

    /// Fetch media blobs (avatars, banners, splashes, emojis, stickers) via encrypted resumable chunks.
    pub async fn fetch_media_blob(
        &self,
        space_id: &SpaceId,
        hash: &BlobHash,
    ) -> anyhow::Result<bool> {
        self.download_blob_resumable(space_id, hash, hash.0.clone(), None)
            .await
    }

    pub async fn fetch_blob_from_space(
        &self,
        space_id: &SpaceId,
        hash: &BlobHash,
    ) -> anyhow::Result<bool> {
        self.fetch_media_blob(space_id, hash).await
    }

    fn apply_encrypted_envelopes(
        &self,
        space_id: &SpaceId,
        envelopes: Vec<EncryptedEnvelope>,
    ) -> anyhow::Result<(usize, Option<(ChannelId, UserId, String)>)> {
        let mut applied = 0usize;
        let mut preview = None;
        for env in envelopes {
            let key = match self.db.get_space_key(space_id, env.epoch)? {
                Some(k) => k,
                None => continue,
            };
            let plaintext = match key.decrypt(&env) {
                Ok(pt) => pt,
                Err(_) => continue,
            };
            let event: SyncEvent = match serde_json::from_slice(&plaintext) {
                Ok(ev) => ev,
                Err(_) => continue,
            };
            if event.space_id != *space_id {
                continue;
            }
            if !matches!(event.payload, EventPayload::MemberJoined { .. })
                && self
                    .db
                    .is_member_kicked(space_id, event.author_id())
                    .unwrap_or(false)
            {
                continue;
            }
            if let EventPayload::KeyEpochRotated { ref sealed_keys, .. } = event.payload {
                let my_hex = self.identity.user_id().to_hex();
                if let Some(sealed) = sealed_keys.get(&my_hex) {
                    if let Ok(next_key) = open_sealed_space_key(
                        &self.identity.x25519_secret,
                        &event.author_cert.x25519_public,
                        sealed,
                    ) {
                        let _ = self.db.save_space_key(space_id, &next_key);
                    }
                }
            }
            if self.db.apply_event(&event).unwrap_or(false) {
                applied += 1;
                if let EventPayload::MessagePosted {
                    ref channel_id,
                    ref content,
                    ..
                } = event.payload
                {
                    if event.author_id() != self.identity.user_id() {
                        preview = Some((channel_id.clone(), event.author_id(), content.clone()));
                    }
                }
            }
        }
        Ok((applied, preview))
    }

    async fn accept_loop(self) {
        while let Some(incoming) = self.endpoint.accept().await {
            let node = self.clone();
            tokio::spawn(async move {
                match incoming.await {
                    Ok(conn) => {
                        let remote_id = conn.remote_id().to_string();
                        {
                            let mut pool = node.peer_conns.lock().await;
                            pool.insert(remote_id, conn.clone());
                        }
                        node.spawn_connection_readers(conn);
                    }
                    Err(e) => {
                        warn!(error = %e, "failed to accept incoming Iroh connection");
                    }
                }
            });
        }
    }

    fn spawn_datagram_reader(&self, conn: iroh::endpoint::Connection) {
        let node = self.clone();
        tokio::spawn(async move {
            while let Ok(bytes) = conn.read_datagram().await {
                if let Ok(dgram) = postcard::from_bytes::<VoiceDatagramEnvelope>(&bytes) {
                    node.handle_voice_envelope(&dgram.space_id, &dgram.envelope);
                }
            }
        });
    }

    fn handle_voice_envelope(&self, space_id: &SpaceId, envelope: &EncryptedEnvelope) {
        let Ok(Some(key)) = self.db.get_space_key(space_id, envelope.epoch) else {
            return;
        };
        let Ok(pt) = key.decrypt(envelope) else {
            return;
        };
        if let Ok(pkt) = postcard::from_bytes::<VoicePacket>(&pt) {
            // Fast-path direct audio delivery straight into VoiceEngine if attached!
            if let Ok(guard) = self.voice_sink.read() {
                if let Some(ref engine) = *guard {
                    engine.push_remote_voice(&pkt);
                }
            }
            let _ = self.events_tx.send(NetEvent::VoicePacketReceived(pkt));
        }
    }

    fn spawn_connection_readers(&self, conn: iroh::endpoint::Connection) {
        self.spawn_datagram_reader(conn.clone());

        let uni_node = self.clone();
        let uni_conn = conn.clone();
        tokio::spawn(async move {
            while let Ok(mut recv) = uni_conn.accept_uni().await {
                let n = uni_node.clone();
                tokio::spawn(async move {
                    if let Ok(req) = read_frame::<_, WireRequest>(&mut recv).await {
                        if let WireRequest::VideoStreamInit {
                            space_id,
                            broadcaster,
                            hop_count,
                            is_webcam,
                        } = req
                        {
                            n.handle_incoming_ordered_video_stream(
                                space_id,
                                broadcaster,
                                hop_count,
                                is_webcam,
                                &mut recv,
                            )
                            .await;
                        } else {
                            n.handle_uni_request(req).await;
                        }
                    }
                });
            }
        });

        let bi_node = self.clone();
        tokio::spawn(async move {
            while let Ok((mut send, mut recv)) = conn.accept_bi().await {
                let n = bi_node.clone();
                tokio::spawn(async move {
                    if let Ok(req) = read_frame::<_, WireRequest>(&mut recv).await {
                        let resp = n.handle_bi_request(req);
                        if write_frame(&mut send, &resp).await.is_ok() {
                            let _ = send.finish();
                        }
                    }
                });
            }
        });
    }

    async fn handle_incoming_ordered_video_stream(
        &self,
        space_id: SpaceId,
        broadcaster: UserId,
        hop_count: u8,
        is_webcam: bool,
        recv: &mut iroh::endpoint::RecvStream,
    ) {
        while let Ok(vframe) = read_frame::<_, VideoStreamFrame>(recv).await {
            // 1. If we are a Tier-1 relay node for this stream, forward immediately onto ordered Tier-2 streams!
            if hop_count == 1 && !is_webcam {
                let children = self
                    .tier1_forward_targets
                    .lock()
                    .ok()
                    .and_then(|m| m.get(&(space_id.clone(), broadcaster)).cloned())
                    .unwrap_or_default();
                if !children.is_empty() {
                    self.enqueue_ordered_video(
                        &children,
                        &space_id,
                        broadcaster,
                        2,
                        false,
                        vframe.envelope.clone(),
                    );
                }
            }

            // 2. Decrypt and emit raw compressed packet for zero-base64 WebView streaming + background decode (Clips).
            if let Ok(Some(key)) = self.db.get_space_key(&space_id, vframe.envelope.epoch) {
                if let Ok(pt) = key.decrypt(&vframe.envelope) {
                    if let Ok(mut packet) = postcard::from_bytes::<VideoPacket>(&pt) {
                        packet.is_webcam = packet.is_webcam || is_webcam;
                        let _ = self.events_tx.send(NetEvent::VideoPacketReady {
                            packet: packet.clone(),
                            hop_count,
                        });
                        let broadcaster_hint = self.peer_hint_for_user(broadcaster);
                        let _ = self.video_decode_tx.try_send(DecodeJob {
                            space_id: space_id.clone(),
                            packet,
                            hop_count,
                            broadcaster_hint,
                        });
                    }
                }
            }
        }
    }

    async fn handle_uni_request(&self, req: WireRequest) {
        match req {
            WireRequest::DmHandshake {
                dm_space_id,
                initiator_cert,
                initiator_profile,
                initiator_hint,
            } => {
                if initiator_cert.verify().is_err() {
                    return;
                }
                let expected_dm =
                    SpaceId::for_dm(self.identity.user_id(), initiator_cert.user_id);
                if dm_space_id != expected_dm {
                    return;
                }
                let dm_key = derive_dm_key(
                    &self.identity.x25519_secret,
                    &initiator_cert.x25519_public,
                );
                let _ = self.db.save_space_key(&dm_space_id, &dm_key);
                let _ = self.db.upsert_profile_local(&initiator_profile);
                let _ = self.db.upsert_peer_hint(&dm_space_id, &initiator_hint);
                let _ = self.db.ensure_placeholder_space(
                    &dm_space_id,
                    &initiator_profile.display_name,
                    initiator_cert.user_id,
                    true,
                    Some(initiator_cert.user_id),
                    1,
                );
                let _ = self.events_tx.send(NetEvent::DmHandshakeReceived {
                    dm_space_id: dm_space_id.clone(),
                    peer_user_id: initiator_cert.user_id,
                    peer_name: initiator_profile.display_name,
                });
                // Sync immediately to pull their initial message!
                let _ = self.sync_space_with_peer(&dm_space_id, &initiator_hint).await;
            }
            WireRequest::GroupDmInvite {
                space_id,
                name,
                sealed_space_key,
                initiator_cert,
                initiator_profile,
                initiator_hint,
                peer_hints,
            } => {
                if initiator_cert.verify().is_err() {
                    return;
                }
                let Ok(key) = open_sealed_space_key(
                    &self.identity.x25519_secret,
                    &initiator_cert.x25519_public,
                    &sealed_space_key,
                ) else {
                    return;
                };
                let _ = self.db.save_space_key(&space_id, &key);
                let _ = self.db.upsert_profile_local(&initiator_profile);
                let _ = self.db.upsert_peer_hint(&space_id, &initiator_hint);
                let my_ep = self.endpoint_id_string();
                for h in peer_hints {
                    if h.endpoint_id != my_ep {
                        let _ = self.db.upsert_peer_hint(&space_id, &h);
                    }
                }
                let _ = self.db.ensure_placeholder_space(
                    &space_id,
                    &name,
                    initiator_cert.user_id,
                    true,
                    None,
                    key.epoch,
                );
                let _ = self.events_tx.send(NetEvent::GroupDmInvited {
                    space_id: space_id.clone(),
                    name,
                    inviter_user_id: initiator_cert.user_id,
                });
                let _ = self.sync_space_with_peer(&space_id, &initiator_hint).await;
            }
            WireRequest::MeshHeartbeat {
                user_id,
                presence,
                sender_hint,
                voice_state,
                space_peers,
            } => {
                if user_id == self.identity.user_id() {
                    return;
                }
                if let Ok(mut map) = self.online_peers.lock() {
                    map.insert(
                        user_id,
                        PeerLivenessEntry {
                            presence,
                            last_seen: Instant::now(),
                            hint: sender_hint.clone(),
                        },
                    );
                }
                let _ = self.events_tx.send(NetEvent::PeerPresenceUpdated {
                    user_id,
                    presence: if presence == PresenceStatus::Invisible {
                        PresenceStatus::Offline
                    } else {
                        presence
                    },
                });
                if let Some(vs) = voice_state {
                    let _ = self.events_tx.send(NetEvent::VoicePresenceUpdated(vs));
                }
                // Merge Peer Exchange (PEX) hints for any Space we actually belong to!
                let my_spaces: std::collections::HashSet<SpaceId> = self
                    .db
                    .list_spaces()
                    .unwrap_or_default()
                    .into_iter()
                    .map(|s| s.id)
                    .collect();
                let my_ep = self.endpoint_id_string();
                for (sid, hints) in space_peers {
                    if my_spaces.contains(&sid) {
                        let _ = self.db.upsert_peer_hint(&sid, &sender_hint);
                        for h in hints {
                            if h.endpoint_id != my_ep {
                                let _ = self.db.upsert_peer_hint(&sid, &h);
                            }
                        }
                    }
                }
            }
            WireRequest::TypingSignal {
                space_id,
                channel_id,
                user_id,
                typing_style,
                custom_typing_text,
            } => {
                let _ = self.events_tx.send(NetEvent::TypingReceived {
                    space_id,
                    channel_id,
                    user_id,
                    typing_style,
                    custom_typing_text,
                });
            }
            WireRequest::VoicePresence(state) => {
                if !state.space_id.0.is_empty() {
                    let _ = self.db.upsert_peer_hint(&state.space_id, &state.peer_hint);
                }
                if let Ok(mut map) = self.online_peers.lock() {
                    map.entry(state.user_id)
                        .and_modify(|e| {
                            e.last_seen = Instant::now();
                            e.hint = state.peer_hint.clone();
                        })
                        .or_insert(PeerLivenessEntry {
                            presence: PresenceStatus::Online,
                            last_seen: Instant::now(),
                            hint: state.peer_hint.clone(),
                        });
                }
                let _ = self.events_tx.send(NetEvent::VoicePresenceUpdated(state));
            }
            WireRequest::RequestKeyframe { broadcaster, .. } => {
                if broadcaster == self.identity.user_id() {
                    let _ = self.events_tx.send(NetEvent::StreamKeyframeRequested);
                }
            }
            WireRequest::WatchStream {
                space_id,
                broadcaster,
                viewer_hint,
                watch,
                ..
            } => {
                if broadcaster != self.identity.user_id() {
                    return;
                }
                let (topo, count) = {
                    let Ok(mut tree) = self.broadcaster_tree.lock() else {
                        return;
                    };
                    let topo = if watch {
                        tree.add_viewer(viewer_hint.clone())
                    } else {
                        if let Ok(mut senders) = self.video_senders.lock() {
                            senders.remove(&(viewer_hint.endpoint_id.clone(), space_id.0.clone(), 1, false));
                        }
                        tree.remove_viewer(&viewer_hint.endpoint_id)
                    };
                    (topo, tree.viewer_count())
                };
                for tier1 in &topo.direct_tier1 {
                    let children = topo
                        .tier1_children
                        .get(&tier1.endpoint_id)
                        .cloned()
                        .unwrap_or_default();
                    self.send_uni_to_peers(
                        std::slice::from_ref(tier1),
                        WireRequest::RelayTreeAssign {
                            space_id: space_id.clone(),
                            broadcaster,
                            forward_to: children,
                        },
                    )
                    .await;
                }
                let _ = self.events_tx.send(NetEvent::RelayViewerCountChanged {
                    viewer_count: count,
                    is_relay_tree_active: count > RelayTreeManager::MAX_DIRECT_VIEWERS,
                });
                if watch {
                    let _ = self.events_tx.send(NetEvent::StreamKeyframeRequested);
                }
            }
            WireRequest::RelayTreeAssign {
                space_id,
                broadcaster,
                forward_to,
            } => {
                if let Ok(mut map) = self.tier1_forward_targets.lock() {
                    if forward_to.is_empty() {
                        map.remove(&(space_id, broadcaster));
                    } else {
                        map.insert((space_id, broadcaster), forward_to);
                    }
                }
            }
            WireRequest::StreamAudioFrame {
                space_id,
                broadcaster,
                hop_count,
                envelope,
            } => {
                if hop_count == 1 {
                    let children = self
                        .tier1_forward_targets
                        .lock()
                        .ok()
                        .and_then(|m| m.get(&(space_id.clone(), broadcaster)).cloned())
                        .unwrap_or_default();
                    if !children.is_empty() {
                        self.send_uni_to_peers(
                            &children,
                            WireRequest::StreamAudioFrame {
                                space_id: space_id.clone(),
                                broadcaster,
                                hop_count: 2,
                                envelope: envelope.clone(),
                            },
                        )
                        .await;
                    }
                }
                if let Ok(Some(key)) = self.db.get_space_key(&space_id, envelope.epoch) {
                    if let Ok(pt) = key.decrypt(&envelope) {
                        if let Ok(packet) = postcard::from_bytes::<StreamAudioPacket>(&pt) {
                            if let Ok(guard) = self.voice_sink.read() {
                                if let Some(ref engine) = *guard {
                                    engine.push_stream_audio(&packet.opus_payload);
                                }
                            }
                        }
                    }
                }
            }
            WireRequest::SoundboardPlayed {
                space_id,
                channel_id,
                user_id,
                clip_id,
                clip_name,
                emoji,
                blob_hash,
                volume_pct,
                is_entrance,
            } => {
                let _ = self.events_tx.send(NetEvent::SoundboardPlayed {
                    space_id,
                    channel_id,
                    user_id,
                    clip_id,
                    clip_name,
                    emoji,
                    blob_hash,
                    volume_pct,
                    is_entrance,
                });
            }
            WireRequest::VoiceFallback { space_id, envelope } => {
                self.handle_voice_envelope(&space_id, &envelope);
            }
            _ => {}
        }
    }

    fn handle_bi_request(&self, req: WireRequest) -> WireResponse {
        match req {
            WireRequest::PushEvent {
                space_id,
                envelope,
                sender_hint,
            } => {
                let _ = self.db.upsert_peer_hint(&space_id, &sender_hint);
                match self.apply_encrypted_envelopes(&space_id, vec![envelope]) {
                    Ok((applied, preview)) => {
                        if applied > 0 {
                            let _ = self.events_tx.send(NetEvent::SpaceSynced {
                                space_id,
                                new_events: applied,
                                latest_message_preview: preview,
                            });
                        }
                        WireResponse::Ack
                    }
                    Err(e) => WireResponse::Error(e.to_string()),
                }
            }
            WireRequest::SyncFrontier {
                space_id,
                known_event_ids,
                sender_hint,
                known_peers,
            } => {
                let _ = self.db.upsert_peer_hint(&space_id, &sender_hint);
                let my_ep = self.endpoint_id_string();
                for h in known_peers {
                    if h.endpoint_id != my_ep {
                        let _ = self.db.upsert_peer_hint(&space_id, &h);
                    }
                }
                let key = match self.db.get_latest_space_key(&space_id) {
                    Ok(Some(k)) => k,
                    _ => return WireResponse::Error("unknown space or missing key".into()),
                };
                let missing_raw = self
                    .db
                    .load_events_not_in(&space_id, &known_event_ids)
                    .unwrap_or_default();
                let mut missing_events = Vec::with_capacity(missing_raw.len());
                for ev in missing_raw {
                    let enc_key = match &ev.payload {
                        EventPayload::KeyEpochRotated { new_epoch, .. } => self
                            .db
                            .get_space_key(&space_id, new_epoch.saturating_sub(1))
                            .ok()
                            .flatten()
                            .unwrap_or_else(|| key.clone()),
                        _ => key.clone(),
                    };
                    if let Ok(pt) = serde_json::to_vec(&ev) {
                        if let Ok(env) = enc_key.encrypt(&pt) {
                            missing_events.push(env);
                        }
                    }
                }
                let responder_known_ids = self.db.list_event_ids(&space_id).unwrap_or_default();
                let mut all_peers = self.db.list_peer_hints(&space_id).unwrap_or_default();
                all_peers.push(self.local_peer_hint());
                WireResponse::SyncDelta {
                    space_id,
                    missing_events,
                    responder_known_ids,
                    responder_hint: self.local_peer_hint(),
                    known_peers: all_peers,
                }
            }
            WireRequest::FetchBlob { hash } => {
                let data = match self.blobs.blob_size(&hash) {
                    Ok(sz) if sz <= 8 * 1024 * 1024 => self.blobs.get_bytes(&hash).ok(),
                    _ => None,
                };
                WireResponse::BlobData { hash, data }
            }
            WireRequest::FetchBlobMeta { hash, .. } => {
                let total_bytes = self.blobs.blob_size(&hash).ok();
                let chunk_size = DEFAULT_CHUNK_SIZE as u32;
                let total_chunks = total_bytes
                    .map(|sz| chunk_count(sz, DEFAULT_CHUNK_SIZE))
                    .unwrap_or(0);
                WireResponse::BlobMeta {
                    hash,
                    total_bytes,
                    chunk_size,
                    total_chunks,
                }
            }
            WireRequest::FetchBlobChunk {
                space_id,
                hash,
                chunk_index,
                chunk_size,
            } => {
                let clamped = (chunk_size as usize).clamp(1, 1024 * 1024);
                let res = (|| -> Option<([u8; 32], EncryptedEnvelope)> {
                    let bytes = self.blobs.read_chunk(&hash, chunk_index, clamped).ok()?;
                    let chunk_blake3 = *blake3::hash(&bytes).as_bytes();
                    let key = self.db.get_latest_space_key(&space_id).ok().flatten()?;
                    let env = key.encrypt(&bytes).ok()?;
                    Some((chunk_blake3, env))
                })();
                match res {
                    Some((chunk_blake3, envelope)) => WireResponse::BlobChunk {
                        hash,
                        chunk_index,
                        chunk_blake3,
                        envelope: Some(envelope),
                    },
                    None => WireResponse::BlobChunk {
                        hash,
                        chunk_index,
                        chunk_blake3: [0u8; 32],
                        envelope: None,
                    },
                }
            }
            _ => WireResponse::Ack,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chudcord_core::{
        crypto::SpaceKey,
        events::{EventPayload, Hlc, SyncEvent},
        model::{ChannelId, MessageId},
    };
    use chudcord_media::EncodedVideoTile;

    #[tokio::test]
    async fn two_iroh_nodes_postcard_sync_dm_handshake_voice_and_ordered_video() {
        let tmp_a = std::env::temp_dir().join(format!("chudcord-v2-a-{}", std::process::id()));
        let tmp_b = std::env::temp_dir().join(format!("chudcord-v2-b-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp_a);
        let _ = std::fs::remove_dir_all(&tmp_b);

        let alice = LocalIdentity::generate("AlicePC");
        let bob = LocalIdentity::generate("BobPC");

        let db_a = Database::open_in_memory().unwrap();
        let db_b = Database::open_in_memory().unwrap();
        let blobs_a = BlobStore::open(tmp_a.clone()).unwrap();
        let blobs_b = BlobStore::open(tmp_b.clone()).unwrap();

        let node_a = NetNode::start_with_relay_mode(
            &alice,
            db_a.clone(),
            blobs_a.clone(),
            false,
            RelayMode::Disabled,
        )
        .await
        .unwrap();
        let node_b = NetNode::start_with_relay_mode(
            &bob,
            db_b.clone(),
            blobs_b.clone(),
            false,
            RelayMode::Disabled,
        )
        .await
        .unwrap();

        let space_id = SpaceId::new();
        let ch_id = ChannelId::new();
        let key = SpaceKey::generate(1);
        db_a.save_space_key(&space_id, &key).unwrap();
        db_b.save_space_key(&space_id, &key).unwrap();

        let create_ev = SyncEvent::create_signed(
            &alice,
            space_id.clone(),
            Hlc::tick(None),
            EventPayload::SpaceCreated {
                name: "P2P Test Space".into(),
                description: "Direct QUIC sync".into(),
                is_dm: false,
                dm_peer_id: None,
                default_text_channel_id: ch_id.clone(),
                default_voice_channel_id: None,
            },
        )
        .unwrap();
        db_a.apply_event(&create_ev).unwrap();

        let blob_hash = blobs_a.put_bytes(b"chudcord-binary-payload-12345").unwrap();
        let msg_ev = SyncEvent::create_signed(
            &alice,
            space_id.clone(),
            Hlc::tick(Some(create_ev.hlc)),
            EventPayload::MessagePosted {
                message_id: MessageId::new(),
                channel_id: ch_id.clone(),
                content: "Synced via binary Postcard over Iroh QUIC!".into(),
                reply_to: None,
                attachments: vec![],
            },
        )
        .unwrap();
        db_a.apply_event(&msg_ev).unwrap();

        let alice_hint = node_a.local_peer_hint();
        let bob_hint = node_b.local_peer_hint();
        db_b.upsert_peer_hint(&space_id, &alice_hint).unwrap();

        let synced = node_b
            .sync_space_with_peer(&space_id, &alice_hint)
            .await
            .expect("sync should succeed");
        assert_eq!(synced, 2);

        let fetched = node_b
            .fetch_blob_from_space(&space_id, &blob_hash)
            .await
            .expect("blob fetch");
        assert!(fetched);

        let mut rx_b = node_b.subscribe();

        // 1. Verify 1-way E2EE DM Handshake (Alice initiates DM without Bob pre-configuring anything!)
        let dm_id = SpaceId::for_dm(alice.user_id(), bob.user_id());
        let alice_prof = UserProfile::default_for(alice.user_id());
        node_a
            .send_dm_handshake(dm_id.clone(), alice_prof, bob_hint.clone())
            .await;

        let got_dm = tokio::time::timeout(Duration::from_secs(4), async {
            loop {
                if let Ok(NetEvent::DmHandshakeReceived { dm_space_id, .. }) = rx_b.recv().await {
                    return dm_space_id;
                }
            }
        })
        .await
        .expect("bob should receive 1-way DM handshake");
        assert_eq!(got_dm, dm_id);
        assert!(db_b.get_latest_space_key(&dm_id).unwrap().is_some());

        // 2. Verify compact binary VoicePacket datagram!
        let pkt = VoicePacket {
            space_id: space_id.0.clone(),
            channel_id: ch_id.0.clone(),
            sender: alice.user_id(),
            sequence: 1,
            timestamp_ms: 20,
            opus_payload: vec![0x11, 0x22, 0x33],
        };
        node_a.send_voice_packet(&space_id, &[bob_hint.clone()], &pkt).await;

        let got_voice = tokio::time::timeout(Duration::from_secs(4), async {
            loop {
                if let Ok(NetEvent::VoicePacketReceived(vp)) = rx_b.recv().await {
                    return vp;
                }
            }
        })
        .await
        .expect("bob should receive compact voice datagram");
        assert_eq!(got_voice.opus_payload, vec![0x11, 0x22, 0x33]);

        // 3. Verify Opt-in WatchStream + Ordered Video Stream + Background Thread Decoding!
        node_b
            .set_watch_stream(
                space_id.clone(),
                ch_id.clone(),
                alice.user_id(),
                alice_hint,
                true,
            )
            .await;
        tokio::time::sleep(Duration::from_millis(120)).await;

        let mut jpg = Vec::new();
        jpeg_encoder::Encoder::new(&mut jpg, 80)
            .encode(&[120u8; 64 * 64 * 4], 64, 64, jpeg_encoder::ColorType::Rgba)
            .unwrap();
        let vpkt = VideoPacket {
            space_id: space_id.0.clone(),
            channel_id: ch_id.0.clone(),
            broadcaster: alice.user_id(),
            width: 64,
            height: 64,
            fps: 60,
            frame_index: 0,
            is_keyframe: true,
            tiles: vec![EncodedVideoTile {
                x: 0,
                y: 0,
                w: 64,
                h: 64,
                jpeg_bytes: jpg,
            }],
            is_webcam: false,
        };
        node_a.broadcast_video_packet(&space_id, &vpkt).await;

        let decoded = tokio::time::timeout(Duration::from_secs(4), async {
            loop {
                if let Ok(NetEvent::DecodedVideoFrameReady { frame, hop_count }) = rx_b.recv().await
                {
                    return (frame, hop_count);
                }
            }
        })
        .await
        .expect("bob should receive background-decoded RGBA video frame");
        assert_eq!(decoded.0.width, 64);
        assert_eq!(decoded.1, 1);

        let _ = std::fs::remove_dir_all(&tmp_a);
        let _ = std::fs::remove_dir_all(&tmp_b);
    }
}
