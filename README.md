# ChudCord

**ChudCord** is a super-lightweight, pure-Rust, serverless Discord alternative built for small-to-medium friend groups (~2–15 peers). It requires **zero self-hosted servers**, uses a native GPU-accelerated `iced` UI, and connects peers directly over the internet using **Iroh QUIC P2P** with public NAT-traversal relays.

---

## Features

- **Serverless P2P Networking (`chudcord-net`)**
  - Direct QUIC peer-to-peer connections over the internet via **Iroh 1.7** (automatic NAT hole-punching + public relays) using compact binary **Postcard** framing (`/chudcord/sync/2`).
  - Full-mesh **Peer Exchange (PEX)** + **5-second Presence Heartbeats** (18s liveness timeout) for true live `ONLINE` vs `OFFLINE` status and zero ghost voice/stream states.
  - Encrypted Spaces & 1-way automatic **X25519 ECDH Direct Messages** (`DmHandshake`) — click any server member to message them immediately without pre-exchanging friend codes, or share `chudcord://invite/...` & `chudcord://user/...` tickets.
  - Decentralized signed CRDT event log persisted in local **SQLite (WAL + FTS5 full-text search)** — offline friends automatically catch up from any online peer on reconnect.
  - **IP-Privacy Relay-Only Mode** to hide direct IP addresses from peers, plus configurable bandwidth & blob cache limits.

- **Discord-Grade P2P Voice Chat (`chudcord-media`)**
  - Live `cpal` (WASAPI) audio capture & playback with device hot-switching, direct QUIC-to-WASAPI audio delivery bypassing the UI thread (<1 ms), and a real-time dBFS Mic Test meter.
  - Pure-Rust **RNNoise** (`nnnoiseless`) neural noise suppression + **RFC 6716 Opus** (`rusty-opus`, 48 kHz) over compact Postcard QUIC unreliable datagrams.
  - Discord-style black Voice Stage with 16:9 participant tiles, live green speaking rings, nested sidebar voice trees, per-user volume & local mute, VAD / global Push-to-Talk (`Mouse4`/`Mouse5`/keyboard), and built-in chimes + custom `.wav`/`.ogg`/`.mp3` audio cues.

- **60 FPS Screen & Window Sharing ("Go Live") with 2-Hop Peer Relay Tree**
  - Persistent Windows DXGI Desktop Duplication (`xcap::VideoRecorder`) + cached window capture, tabbed Monitor & Application source picker with live thumbnails, 720p/1080p, 30/60 FPS, and optional **Windows WASAPI System Audio Loopback** (stereo Opus).
  - Multi-core **Tile-Delta SIMD** video codec (`fast_image_resize` AVX2 + `rayon` 8-strip parallel `jpeg-encoder` SIMD + `zune-jpeg` SIMD + `128×64` dirty-tile skipping) over persistent ordered per-viewer QUIC streams with 2-frame backpressure and a dedicated background decoder thread.
  - Opt-in **Watch Stream**: direct P2P for 1–3 viewers, automatic **2-hop peer-relay tree** for 4+ viewers so the broadcaster's upload stays bounded.

- **Authentic Discord Desktop UI & Free Nitro-Grade Profiles (`chudcord-ui`)**
  - Faithful current Discord desktop layout: 72px Server Rail with **Home (Friends & Direct Messages)** squircle, 240px sidebar with clickable **Server Dropdown Menu**, collapsible channels, stacked **Voice Connected** & **User Bar** dock with overlapping cutout presence dots, **Friends** view (`Online` / `All` / `Add Friend` + `Active Now`), **Channel Welcome Hero**, date separators, **hover-only floating message action toolbars**, drag-and-drop file attachments, live `ONLINE`/`OFFLINE` member list, clickable **Profile Popouts** with inline quick-DM, and full-screen **Settings** with circular `ESC` close button.
  - Default **Discord Dark** theme plus built-in presets (**Obsidian Dark**, **OLED Pitch**, **Catppuccin Mocha**, **Nord Frost**, **Chud Light**), live color swatches, Cozy/Compact message density, corner radius/font/sidebar sliders, and `.toml` theme import/export.
  - Free Nitro-grade profiles, Windows System Tray, native Windows 10/11 Toast Notifications, Start-on-Boot toggle, Global Hotkeys, `Ctrl+K` Quick Switcher, and Root Identity Recovery Phrase + Argon2id encrypted backup/restore.

---

## Workspace Structure

```text
├── ARCHITECTURE.md           # Full technical architecture & protocol spec
├── Cargo.toml                # Cargo workspace manifest
└── crates/
    ├── chudcord-core/        # Cryptography, Ed25519 root/device identity, CRDT events, theme & config schemas
    ├── chudcord-storage/     # SQLite WAL + FTS5, BLAKE3 LRU blob cache, TOML config/themes
    ├── chudcord-net/         # Iroh P2P Postcard sync, PEX/heartbeats, DmHandshake, QUIC voice, ordered video relay tree
    ├── chudcord-media/       # cpal WASAPI, pure-Rust Opus + RNNoise, DXGI xcap + Tile-Delta SIMD 60fps codec, rodio cues
    └── chudcord-ui/          # Native `iced` Discord-style desktop client + Windows tray/hotkeys/toasts
```

---

## Building & Running

Requires Rust (MSVC toolchain on Windows). Zero external C/CMake/NASM dependencies are needed.

```powershell
# Run automated tests (crypto, CRDT/FTS5, Opus+RNNoise, Tile-Delta SIMD, 2-hop relay tree, live 2-node Iroh P2P)
cargo test --workspace

# Build optimized release binary
cargo build --release

# Launch ChudCord
.\target\release\chudcord.exe

# Optional ultra-low-RAM software renderer mode
$env:ICED_BACKEND = "tiny-skia"; .\target\release\chudcord.exe
```

### Testing Two Peers Locally

```powershell
$env:CHUDCORD_DATA_DIR = "$PWD\chudcord-data\peer2"
.\target\release\chudcord.exe
```

Click **Invite** in window 1, click **+** -> **Join Invite** in window 2, and start chatting, talking, or screen sharing over encrypted P2P!
