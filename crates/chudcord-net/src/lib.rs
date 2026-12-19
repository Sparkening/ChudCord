pub mod protocol;
pub mod relay_tree;

use std::collections::HashMap;
use std::net::SocketAddr;
use std::str::FromStr;
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use chudcord_core::{
    crypto::{open_sealed_space_key, EncryptedEnvelope},
    events::{EventPayload, SyncEvent},
    identity::{LocalIdentity, UserId},
    model::{BlobHash, ChannelId, PeerHint, SpaceId},
};
use chudcord_media::{StreamAudioPacket, VideoPacket, VoicePacket};
use chudcord_storage::{BlobStore, Database};
use iroh::{endpoint::presets, Endpoint, EndpointAddr, EndpointId, RelayMode, RelayUrl, SecretKey};
use tokio::sync::{broadcast, Mutex as AsyncMutex};
use tracing::{debug, info, warn};

pub use protocol::VoiceParticipantState;
use protocol::{
    read_frame, write_frame, VoiceDatagramEnvelope, WireRequest, WireResponse, CHUDCORD_SYNC_ALPN,
};
use relay_tree::RelayTreeManager;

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
    BlobFetched {
        hash: BlobHash,
    },
    TypingReceived {
        space_id: SpaceId,
        channel_id: ChannelId,
        user_id: UserId,
    },
    VoicePresenceUpdated(VoiceParticipantState),
    VoicePacketReceived(VoicePacket),
    VideoPacketReceived {
        packet: VideoPacket,
        hop_count: u8,
    },
    StreamAudioReceived(StreamAudioPacket),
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

/// Cloneable handle to the live Iroh 1.x QUIC P2P node (sync, blobs, voice datagrams, 2-hop video tree).
#[derive(Clone)]
pub struct NetNode {
    endpoint: Endpoint,
    identity: Arc<LocalIdentity>,
    db: Database,
    blobs: BlobStore,
    relay_only_ip_privacy: Arc<RwLock<bool>>,
    events_tx: broadcast::Sender<NetEvent>,
    /// Persistent QUIC connection pool keyed by remote EndpointId string.
    peer_conns: Arc<AsyncMutex<HashMap<String, iroh::endpoint::Connection>>>,
    /// Broadcaster's opt-in viewer relay tree (direct for 1–3, 2-hop for 4+).
    broadcaster_tree: Arc<Mutex<RelayTreeManager>>,
    /// If we are a Tier-1 viewer forwarding someone else's stream to Tier-2 peers:
    /// (space_id, broadcaster) -> child PeerHints to forward packets to.
    tier1_forward_targets: Arc<Mutex<HashMap<(SpaceId, UserId), Vec<PeerHint>>>>,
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

        let endpoint = Endpoint::builder(presets::N0)
            .secret_key(secret_key)
            .relay_mode(relay_mode)
            .alpns(vec![CHUDCORD_SYNC_ALPN.to_vec()])
            .bind()
            .await?;

        let (events_tx, _) = broadcast::channel(1024);

        let node = Self {
            endpoint,
            identity: Arc::new(identity.clone()),
            db,
            blobs,
            relay_only_ip_privacy: Arc::new(RwLock::new(relay_only_ip_privacy)),
            events_tx,
            peer_conns: Arc::new(AsyncMutex::new(HashMap::new())),
            broadcaster_tree: Arc::new(Mutex::new(RelayTreeManager::default())),
            tier1_forward_targets: Arc::new(Mutex::new(HashMap::new())),
        };

        // Wait briefly for relay readiness and notify UI.
        let online_node = node.clone();
        tokio::spawn(async move {
            let _ = tokio::time::timeout(Duration::from_secs(8), online_node.endpoint.online()).await;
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
        });

        // Accept incoming QUIC peer connections.
        let accept_node = node.clone();
        tokio::spawn(async move {
            accept_node.accept_loop().await;
        });

        // Periodic background anti-entropy sync for offline catch-up.
        let sync_node = node.clone();
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(20));
            interval.tick().await;
            loop {
                interval.tick().await;
                sync_node.sync_all_spaces().await;
            }
        });

        Ok(node)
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

    /// Acquire or reuse a persistent QUIC connection to `peer`, also spawning a datagram reader on it.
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

        // Spawn symmetric readers so outbound pooled connections receive datagrams, uni & bi streams!
        self.spawn_connection_readers(conn.clone());

        let mut pool = self.peer_conns.lock().await;
        pool.insert(peer.endpoint_id.clone(), conn.clone());
        Ok(conn)
    }

    /// Send an encrypted Opus voice packet via QUIC unreliable datagrams to all peers in a voice channel.
    pub async fn send_voice_packet(&self, space_id: &SpaceId, peers: &[PeerHint], packet: &VoicePacket) {
        let Ok(Some(key)) = self.db.get_latest_space_key(space_id) else {
            return;
        };
        let Ok(pt) = serde_json::to_vec(packet) else {
            return;
        };
        let Ok(env) = key.encrypt(&pt) else {
            return;
        };
        let dgram = VoiceDatagramEnvelope {
            space_id: space_id.clone(),
            envelope: env.clone(),
        };
        let Ok(dgram_bytes) = serde_json::to_vec(&dgram) else {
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
                    // Prefer zero-head-of-line QUIC unreliable datagrams; fallback to uni stream if needed.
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

    /// Broadcast an H.264 video packet to opt-in Tier-1 viewers (which auto-forward to Tier-2!).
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
        let Ok(pt) = serde_json::to_vec(packet) else {
            return;
        };
        let Ok(env) = key.encrypt(&pt) else {
            return;
        };
        self.send_uni_to_peers(
            &targets,
            WireRequest::VideoFrame {
                space_id: space_id.clone(),
                broadcaster: packet.broadcaster,
                hop_count: 1,
                envelope: env,
            },
        )
        .await;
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
        let Ok(pt) = serde_json::to_vec(packet) else {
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
        let _ = self.events_tx.send(NetEvent::RelayViewerCountChanged {
            viewer_count: 0,
            is_relay_tree_active: false,
        });
    }

    /// Opt-in or opt-out of watching a friend's screen share.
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

    /// Broadcast our live Voice Channel presence (joined/left/muted/deafened/sharing) to all Space peers.
    pub async fn broadcast_voice_presence(&self, state: VoiceParticipantState) {
        let hints = self.db.list_peer_hints(&state.space_id).unwrap_or_default();
        self.send_uni_to_peers(&hints, WireRequest::VoicePresence(state))
            .await;
    }

    /// Broadcast an ephemeral typing indicator to all peers in the Space.
    pub async fn broadcast_typing(&self, space_id: SpaceId, channel_id: ChannelId) {
        let hints = self.db.list_peer_hints(&space_id).unwrap_or_default();
        self.send_uni_to_peers(
            &hints,
            WireRequest::TypingSignal {
                space_id,
                channel_id,
                user_id: self.identity.user_id(),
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

    /// Encrypt and broadcast a locally generated SyncEvent to all known peers in the Space.
    pub async fn broadcast_event(&self, space_id: &SpaceId, event: &SyncEvent) -> anyhow::Result<()> {
        let key = match self.db.get_latest_space_key(space_id)? {
            Some(k) => k,
            None => return Ok(()),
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

    /// Perform two-way anti-entropy frontier sync with a specific peer for a Space.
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
        let req = WireRequest::SyncFrontier {
            space_id: space_id.clone(),
            known_event_ids: my_known,
            sender_hint: self.local_peer_hint(),
        };
        write_frame(&mut send, &req).await?;
        let _ = send.finish();

        let resp: WireResponse = read_frame(&mut recv).await?;
        match resp {
            WireResponse::SyncDelta {
                missing_events,
                responder_known_ids,
                responder_hint,
                ..
            } => {
                let _ = self.db.upsert_peer_hint(space_id, &responder_hint);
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

    pub async fn fetch_blob_from_space(
        &self,
        space_id: &SpaceId,
        hash: &BlobHash,
    ) -> anyhow::Result<bool> {
        if self.blobs.exists(hash) {
            return Ok(true);
        }
        let hints = self.db.list_peer_hints(space_id)?;
        let my_id = self.endpoint_id_string();
        for hint in hints {
            if hint.endpoint_id == my_id {
                continue;
            }
            if let Ok(conn) = self.get_or_connect(&hint).await {
                if let Ok((mut send, mut recv)) = conn.open_bi().await {
                    let req = WireRequest::FetchBlob { hash: hash.clone() };
                    if write_frame(&mut send, &req).await.is_ok() {
                        let _ = send.finish();
                        if let Ok(WireResponse::BlobData {
                            data: Some(bytes), ..
                        }) = read_frame::<_, WireResponse>(&mut recv).await
                        {
                            let actual = BlobHash::from_bytes(&bytes);
                            if actual == *hash {
                                self.blobs.put_bytes(&bytes)?;
                                let _ = self.events_tx.send(NetEvent::BlobFetched {
                                    hash: hash.clone(),
                                });
                                return Ok(true);
                            }
                        }
                    }
                }
            }
        }
        Ok(false)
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
            // If an Admin/Owner rotated the Space key, unseal our new epoch key immediately.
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
                if let Ok(dgram) = serde_json::from_slice::<VoiceDatagramEnvelope>(&bytes) {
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
        if let Ok(pkt) = serde_json::from_slice::<VoicePacket>(&pt) {
            let _ = self.events_tx.send(NetEvent::VoicePacketReceived(pkt));
        }
    }

    fn spawn_connection_readers(&self, conn: iroh::endpoint::Connection) {
        // 1. Spawn QUIC datagram reader for real-time Opus voice packets.
        self.spawn_datagram_reader(conn.clone());

        // 2. Spawn unidirectional stream reader for ephemeral signals, video frames, and relay traffic.
        let uni_node = self.clone();
        let uni_conn = conn.clone();
        tokio::spawn(async move {
            while let Ok(mut recv) = uni_conn.accept_uni().await {
                let n = uni_node.clone();
                tokio::spawn(async move {
                    if let Ok(req) = read_frame::<_, WireRequest>(&mut recv).await {
                        n.handle_uni_request(req).await;
                    }
                });
            }
        });

        // 3. Spawn bidirectional request/response stream handler (sync, blobs, live event push).
        let bi_node = self.clone();
        tokio::spawn(async move {
            while let Ok((mut send, mut recv)) = conn.accept_bi().await {
                let req: WireRequest = match read_frame(&mut recv).await {
                    Ok(r) => r,
                    Err(_) => break,
                };
                let resp = bi_node.handle_bi_request(req);
                if write_frame(&mut send, &resp).await.is_err() {
                    break;
                }
                let _ = send.finish();
            }
        });
    }

    async fn handle_uni_request(&self, req: WireRequest) {
        match req {
            WireRequest::TypingSignal {
                space_id,
                channel_id,
                user_id,
            } => {
                let _ = self.events_tx.send(NetEvent::TypingReceived {
                    space_id,
                    channel_id,
                    user_id,
                });
            }
            WireRequest::VoicePresence(state) => {
                let _ = self.db.upsert_peer_hint(&state.space_id, &state.peer_hint);
                let _ = self.events_tx.send(NetEvent::VoicePresenceUpdated(state));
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
                        tree.add_viewer(viewer_hint)
                    } else {
                        tree.remove_viewer(&viewer_hint.endpoint_id)
                    };
                    (topo, tree.viewer_count())
                };
                // Push updated 2-hop relay assignments to every Tier-1 viewer.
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
            WireRequest::VideoFrame {
                space_id,
                broadcaster,
                hop_count,
                envelope,
            } => {
                // If we are a Tier-1 relay node for this stream, forward immediately to our Tier-2 children!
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
                            WireRequest::VideoFrame {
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
                        if let Ok(packet) = serde_json::from_slice::<VideoPacket>(&pt) {
                            let _ = self.events_tx.send(NetEvent::VideoPacketReceived {
                                packet,
                                hop_count,
                            });
                        }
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
                        if let Ok(packet) = serde_json::from_slice::<StreamAudioPacket>(&pt) {
                            let _ = self.events_tx.send(NetEvent::StreamAudioReceived(packet));
                        }
                    }
                }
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
            } => {
                let _ = self.db.upsert_peer_hint(&space_id, &sender_hint);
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
                    if let Ok(pt) = serde_json::to_vec(&ev) {
                        if let Ok(env) = key.encrypt(&pt) {
                            missing_events.push(env);
                        }
                    }
                }
                let responder_known_ids = self.db.list_event_ids(&space_id).unwrap_or_default();
                WireResponse::SyncDelta {
                    space_id,
                    missing_events,
                    responder_known_ids,
                    responder_hint: self.local_peer_hint(),
                }
            }
            WireRequest::FetchBlob { hash } => {
                let data = self.blobs.get_bytes(&hash).ok();
                WireResponse::BlobData { hash, data }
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

    #[tokio::test]
    async fn two_iroh_nodes_sync_encrypted_space_blobs_and_voice_datagrams() {
        let tmp_a = std::env::temp_dir().join(format!("chudcord-test-a-{}", std::process::id()));
        let tmp_b = std::env::temp_dir().join(format!("chudcord-test-b-{}", std::process::id()));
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
                content: "Synced directly over Iroh QUIC!".into(),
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

        let bob_msgs = db_b.list_messages(&ch_id, 10).unwrap();
        assert_eq!(bob_msgs.len(), 1);
        assert_eq!(bob_msgs[0].content, "Synced directly over Iroh QUIC!");

        let fetched = node_b
            .fetch_blob_from_space(&space_id, &blob_hash)
            .await
            .expect("blob fetch");
        assert!(fetched);
        assert_eq!(
            blobs_b.get_bytes(&blob_hash).unwrap(),
            b"chudcord-binary-payload-12345"
        );

        // Verify live encrypted VoicePacket transmission over Iroh QUIC!
        let mut rx_b = node_b.subscribe();
        let pkt = VoicePacket {
            space_id: space_id.0.clone(),
            channel_id: ch_id.0.clone(),
            sender: alice.user_id(),
            sequence: 1,
            timestamp_ms: 20,
            opus_payload: vec![0xAB, 0xCD, 0xEF],
        };
        node_a.send_voice_packet(&space_id, &[bob_hint], &pkt).await;

        let got_voice = tokio::time::timeout(Duration::from_secs(4), async {
            loop {
                if let Ok(NetEvent::VoicePacketReceived(vp)) = rx_b.recv().await {
                    return vp;
                }
            }
        })
        .await
        .expect("bob should receive encrypted voice datagram");
        assert_eq!(got_voice.opus_payload, vec![0xAB, 0xCD, 0xEF]);

        let _ = std::fs::remove_dir_all(&tmp_a);
        let _ = std::fs::remove_dir_all(&tmp_b);
    }
}
