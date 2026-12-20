# ChudCord — Architecture & Design Specification

**ChudCord** is a super-lightweight, pure-Rust, serverless Discord alternative designed for small-to-medium friend groups (~2–15 peers). It requires **zero self-hosted servers**, stays around **~30–60 MB RAM** idle with a GPU-accelerated native UI (`iced`), and provides free Nitro-grade profiles, deep client customization, Discord-grade voice chat, and hardware-accelerated screen sharing.

---

## 1. Agreed Design Decisions

| Area | Decision |
|---|---|
| **Networking** | Pure P2P over the internet via **Iroh 1.7** (QUIC + free public NAT-traversal relays/STUN) with compact binary **Postcard** framing (`/chudcord/sync/2`), full-mesh **Peer Exchange (PEX)**, and **5s Presence Heartbeats** (18s liveness timeout) for ~2–15 peer friend groups. |
| **Persistence & Offline Sync** | Decentralized peer-synced history: signed append-only event log / CRDT persisted locally in **SQLite** (+ FTS5 full-text search). Offline friends catch up automatically from any online peer on reconnect. |
| **Social Model & Permissions** | **Spaces** (Discord-like servers with text & voice channels) + **Home (Friends & 1:1 DMs)** with automatic 1-way X25519 **`DmHandshake`** (no pre-exchanged codes required), lightweight roles (**Owner / Admin / Member**), and copy-pasteable invite tickets (`chudcord://...`). |
| **Target Platforms** | **Windows-first** with cross-platform Rust traits isolating platform-specific capture/audio/tray backends so Linux & macOS can be added cleanly. |
| **UI Stack** | **`iced 0.14`** (pure Rust, GPU-accelerated via `wgpu`), Elm architecture, matching the current Discord desktop client (Server Rail + Home/Friends, Server dropdown, hover-only floating message toolbars, overlapping cutout status dots, 16:9 black Voice Stage, full-screen Settings with `ESC`). |
| **Voice Chat** | **Opus** over binary Postcard Iroh QUIC unreliable datagrams in a P2P mesh with direct QUIC-to-WASAPI mixer delivery, VAD + Push-to-Talk, **RNNoise** (`nnnoiseless`) noise suppression, per-user volume/local mute, device picker & mic test. |
| **Screen Sharing** | Persistent DXGI Desktop Duplication (`xcap::VideoRecorder`) + cached window capture + optional WASAPI loopback stereo Opus, 720p/1080p 30/60fps, multi-core **Tile-Delta SIMD** codec (`fast_image_resize` AVX2 + `rayon` 8-strip parallel `jpeg-encoder` SIMD + `zune-jpeg` SIMD + `128×64` dirty-tile skipping) over persistent ordered per-viewer QUIC streams with 2-frame backpressure and a dedicated background decoder thread. |
| **Screen Share Fan-out** | Opt-in **"Watch Stream"**; direct P2P for 1–3 viewers, automatic **2-hop peer-relay tree** for 4+ viewers so the broadcaster's upload isn't saturated. |
| **Text Chat & Media** | Markdown & code blocks, replies, emoji reactions, message edits/deletes, local full-text search, P2P image/file attachments via content-addressed BLAKE3 blobs (`iroh-blobs`) with size/cache caps. |
| **Client Customization** | Built-in presets + live in-app theme editor & importable **TOML** theme files (colors, accents, fonts, spacing, radii), Cozy/Compact layout density, custom `.wav`/`.ogg` audio cues, full global & in-app keybind remapping. |
| **Profile Customization** | Free Nitro-grade profiles: display name, static/animated avatar, profile banner, bio, pronouns, profile card accent colors, presence (Online/Idle/DND/Invisible) + custom status, per-Space nicknames & avatars. |
| **Identity, Privacy & General** | Root Ed25519 identity + encrypted backup / recovery phrase, device-subkey architecture (single device in v1, multi-device ready), IP-privacy relay-only toggle, configurable cache/bandwidth caps, tray & notifications. |

---

## 2. Cargo Workspace Architecture

```text
chudcord/
├── Cargo.toml                  # Workspace manifest
├── ARCHITECTURE.md             # This specification
└── crates/
    ├── chudcord-core/          # Pure domain types, crypto/identity, CRDT events, theme/config schemas
    ├── chudcord-storage/       # SQLite persistence (WAL + FTS5), encrypted keystore, local blob cache
    ├── chudcord-net/           # Iroh P2P node, gossip/sync protocol, DM transport, blob sync, relay tree
    ├── chudcord-media/         # Trait-based audio/video capture, Opus + RNNoise voice, WGC + H.264 share
    └── chudcord-ui/            # Native `iced` desktop binary (app state, views, theme engine, settings)
```

### Dependency Flow (Strict DAG)

```text
chudcord-ui
 ├── chudcord-core
 ├── chudcord-storage ── chudcord-core
 ├── chudcord-net     ── chudcord-core, chudcord-storage
 └── chudcord-media   ── chudcord-core
```

Keeping `chudcord-core` free of async runtimes, SQLite, networking, and UI dependencies ensures fast incremental builds and rock-solid unit testing.

---

## 3. Core Architecture Details

### 3.1 Identity, Device Subkeys & Encryption

- **Root Identity Key (`Ed25519`)**: Represents the user permanently. Its 32-byte public key is the `UserId`.
  - Exportable as an Argon2id + XChaCha20-Poly1305 encrypted backup bundle or 24-word recovery phrase.
- **Device Subkey (`Ed25519` + `X25519`)**: Generated per installation and signed by the Root Identity Key (`DeviceCertificate`).
  - v1 runs a single active device, while every signed event and peer envelope carries `(UserId, DeviceId, DeviceCertificate)` so multi-device sync can be enabled later without breaking the wire format or storage schema.
- **Space Encryption & Kick/Revocation**:
  - Every Space has an epoch-numbered symmetric key (`SpaceKey`, XChaCha20-Poly1305, `epoch: u32`).
  - Space events are signed by the author's device key and encrypted with the active `SpaceKey` before replication so relays and non-members cannot read metadata or content.
  - Kicking a member causes an Owner/Admin to increment `epoch`, generate a new `SpaceKey`, and distribute it encrypted to each remaining member's X25519 key.
- **Invite Tickets (`chudcord://invite/...`)**:
  - Base64url-encoded CBOR/JSON payload containing: `space_id`, `space_name`, `epoch`, `space_key`, `inviter_user_id`, and bootstrap `NodeAddr` hints (Iroh `EndpointId` + relay URL).
- **1:1 Direct Messages**:
  - Deterministic `DmChannelId = BLAKE3(min(user_a, user_b) || max(user_a, user_b))`, encrypted via X25519 ECDH derived shared secret + XChaCha20-Poly1305.

### 3.2 Decentralized Sync & SQLite Schema

Every mutation in a Space or DM is modeled as an immutable, content-addressed, signed **`SyncEvent`**:
- `event_id`: BLAKE3 hash of canonical event body (`[u8; 32]`)
- `space_id` (or `dm_id`)
- `author`: `UserId` + `device_id` + `signature`
- `hlc`: Hybrid Logical Clock (`(physical_ms, logical_counter, author_tiebreak)`) for deterministic causal ordering across peers
- `payload`: enum of:
  - `SpaceCreated`, `SpaceUpdated`
  - `ChannelCreated`, `ChannelUpdated`, `ChannelDeleted`
  - `MemberJoined`, `MemberRoleUpdated`, `MemberKicked`
  - `MessagePosted`, `MessageEdited`, `MessageDeleted`
  - `ReactionAdded`, `ReactionRemoved`
  - `ProfileUpdated` (global LWW record), `SpaceMemberProfileUpdated` (per-Space nickname/avatar LWW)
  - `KeyEpochRotated`

**Anti-Entropy Sync, PEX & Heartbeat Protocol (over Iroh ALPN `/chudcord/sync/2`, binary `postcard` framing)**:
1. **Live broadcast & 1-way `DmHandshake`**: Online peers in a Space exchange new `SyncEvent` envelopes immediately over QUIC streams. Clicking any member sends a `DmHandshake` carrying the initiator's signed `DeviceCertificate` and `PeerHint` so the recipient automatically derives the shared X25519 `dm_key` and syncs the thread.
2. **5s Mesh Heartbeats & Peer Exchange (PEX)**: Every 5 seconds, nodes broadcast `MeshHeartbeat` with live `PresenceStatus`, `VoiceParticipantState`, and per-Space `PeerHint` lists so peers discover each other directly even if the original inviter goes offline; peers silent for >18s are pruned to `Offline`.
3. **Offline catch-up**: When two peers connect (or periodically every 15s), they exchange compact **frontier summaries** (known `event_id` set per Space). Missing events are streamed over a bidirectional QUIC stream, verified (signature + permissions), persisted to SQLite, and projected into materialized views (`messages`, `messages_fts`, `channels`, `members`, `profiles`).
4. **Attachments & Profile Media**: Stored by BLAKE3 hash (`BlobHash`). Messages and profiles reference `(hash, mime, size, filename)`. Peers fetch blobs lazily on demand (or auto-fetch below the user's configured `auto_download_max_bytes` setting) with LRU disk cache eviction.

### 3.3 Voice & Screen Sharing Pipeline (`chudcord-media`)

All OS-specific capture and audio playback sits behind traits:
- `AudioBackend` (Windows: `cpal` / WASAPI; Linux: PipeWire/Pulse; macOS: CoreAudio)
- `ScreenCaptureBackend` (Windows: `Windows.Graphics.Capture` + WASAPI process loopback; Linux: PipeWire portal; macOS: ScreenCaptureKit)
- `VideoCodecBackend` (Windows: Media Foundation H.264 MFT with OpenH264 software fallback)

**Voice Transport (ALPN `/chudcord/voice/1`)**:
- 20ms PCM frames (48 kHz mono) -> optional RNNoise (`nnnoiseless`) denoising -> VAD / PTT gate -> Opus encode (~48 kbps) -> encrypted QUIC unreliable datagram with `(channel_id, seq, timestamp)`.
- Receiver jitter buffer -> Opus decode -> per-user gain/mute mixer -> output device.

**Screen Share Transport & 2-Hop Peer Relay Tree (ordered QUIC streams, Tile-Delta SIMD)**:
- Broadcaster captures via persistent Windows DXGI Desktop Duplication (`xcap::VideoRecorder`) or cached window handles, downscales with AVX2 `fast_image_resize`, and encodes 8-strip parallel SIMD JPEG keyframes + `128×64` dirty-tile deltas (0 bytes on idle desktop, adaptive bitrate) plus optional 48kHz stereo Opus system audio.
- Each viewer receives frames over a single persistent ordered QUIC stream (`VideoStreamInit` + `VideoStreamFrame`) fed by a bounded 2-frame backpressure queue (drops stale frames + triggers a fresh keyframe on congestion instead of queuing lag) and decoded on a dedicated background OS thread (`chudcord-video-decoder`) into `Arc<Vec<u8>>`.
- Only peers who click **"Watch Stream"** subscribe.
- **1–3 viewers**: direct QUIC stream from broadcaster.
- **4+ viewers**: broadcaster designates up to 3 Tier-1 viewers and assigns remaining Tier-2 viewers to forward from a Tier-1 peer. If a Tier-1 peer disconnects, Tier-2 viewers seamlessly re-parent to broadcaster or another Tier-1 peer and request an immediate keyframe.

### 3.4 Client Customization & Theme Engine

- Themes are stored as human-editable **TOML** files in `<data_dir>/themes/*.toml` and loaded live without restart.
- Theme schema covers:
  - Semantic color tokens (surface layers 0–3, accent, accent hover, text primary/secondary/muted, status online/idle/dnd/offline, danger/success/warning, borders, chat bubble/hover tint).
  - Typography (font family, base font size, code font size, line height).
  - Geometry (corner radii for panels/buttons/avatars, message spacing, Cozy vs Compact density).
  - Optional custom audio cue file paths (`join.ogg`, `leave.ogg`, `message.ogg`, `mention.ogg`, `mute.ogg`, `deafen.ogg`).
- General settings persisted in `<data_dir>/config.toml`:
  - Profile preferences, audio/video devices, PTT/keybind map, notification rules, IP-privacy relay-only mode, bandwidth & blob cache limits, tray/startup flags.

---

## 4. Implementation Milestones

### Milestone 1 — Foundation, Identity, Themeable UI & P2P Text Chat *(Completed)*
- [x] Architecture & design specification (`ARCHITECTURE.md`)
- [x] Cargo workspace scaffold (`core`, `storage`, `net`, `media`, `ui`)
- [x] `chudcord-core`: Ed25519 root + device identity, Space/DM crypto, signed `SyncEvent` CRDT model, invite tickets, TOML theme & config schemas (with built-in presets: Dark, OLED Black, Light, Catppuccin Mocha, Nord)
- [x] `chudcord-storage`: SQLite WAL database, migrations, event log + materialized projections + FTS5 full-text search, encrypted identity keystore, local blob cache with LRU cap
- [x] `chudcord-net`: Real Iroh P2P endpoint (with optional relay-only IP privacy mode), Space & DM sync protocol (live stream + offline frontier catch-up), P2P invite join, blob transfer
- [x] `chudcord-ui`: Native `iced` desktop app with:
  - Discord-inspired 4-pane layout (Space rail, Channel/DM sidebar, Chat/Stage view, Member list)
  - Create/join Spaces via copy-pasteable `chudcord://` invite tickets, create text/voice channels, 1:1 DMs
  - Rich text chat: Markdown rendering, replies, emoji reactions, edit/delete, local FTS5 search bar, P2P file/image attachments
  - Full Profile editor (display name, avatar, banner, bio, pronouns, accent colors, presence, custom status, per-Space nickname)
  - Live Theme Editor + preset switcher + TOML theme import/export + Cozy/Compact density toggle
  - General Settings panel (Identity backup/recovery export, Network/IP-privacy relay toggle, Cache & bandwidth limits, Keybinds, Audio device selection prep)

### Milestone 2 — Discord-Grade P2P Voice Chat *(Completed)*
- [x] `cpal` 0.18 audio capture/playback backend + real device picker, hot-switch & live dBFS mic test meter
- [x] Pure-Rust RFC 6716 Opus (`rusty-opus`) + `nnnoiseless` (RNNoise) noise suppression + VAD / global Windows Push-to-Talk (including Mouse4/Mouse5)
- [x] Full-mesh encrypted voice datagrams over Iroh QUIC + live green speaking rings + per-user volume & local mute
- [x] Built-in soft harmonic audio cues + custom `.wav`/`.ogg`/`.mp3` overrides via `rodio`

### Milestone 3 — Screen Sharing & 2-Hop Relay Tree *(Completed)*
- [x] `xcap` monitor & individual window enumeration + live thumbnail source picker modal
- [x] System audio loopback via Windows WASAPI (`cpal`) -> stereo 96kbps Opus
- [x] Pure-Rust SIMD H.264 encode/decode (`rusty_h264`, zero-lookahead fast profile) + live RGBA GPU display in `iced`
- [x] Opt-in "Watch Stream" UX + automatic 2-hop peer-relay tree (`RelayTreeManager`) for 4+ viewers + theater fullscreen & telemetry

### Milestone 4 — Polish, Tray Integration & Desktop Experience *(Completed)*
- [x] Windows System Tray icon & menu (`tray-icon`), native Windows 10/11 Toast notifications (`winrt-toast-reborn`), Start-on-Boot registry helper
- [x] Global Windows hotkeys (Mute, Deafen, Push-to-Talk), `Ctrl+K` Quick Switcher, Space Settings & Kick + SpaceKey Epoch Rotation
- [x] In-app Identity Restore from Recovery Phrase / Encrypted Backup, Markdown rendering, inline image previews + lightbox, clickable Nitro profile popouts
- [ ] Future: Multi-device read-state sync + Linux/macOS native desktop tray/hotkey QA
