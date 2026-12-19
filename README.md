# ChudCord

**ChudCord** is a super-lightweight, pure-Rust, serverless Discord alternative built for small-to-medium friend groups (~2–15 peers). It requires **zero self-hosted servers**, uses a native GPU-accelerated `iced` UI, and connects peers directly over the internet using **Iroh QUIC P2P** with public NAT-traversal relays.

---

## Features

- **Serverless P2P Networking (`chudcord-net`)**
  - Direct QUIC peer-to-peer connections over the internet via **Iroh 1.7** (automatic NAT hole-punching + public relays).
  - Encrypted Spaces & 1:1 Direct Messages (XChaCha20-Poly1305 + X25519 ECDH) with copy-pasteable `chudcord://invite/...` and `chudcord://user/...` tickets.
  - Decentralized signed CRDT event log persisted in local **SQLite (WAL + FTS5 full-text search)** — offline friends automatically catch up from any online peer on reconnect.
  - **IP-Privacy Relay-Only Mode** to hide direct IP addresses from peers, plus configurable bandwidth & blob cache limits.

- **Discord-Grade P2P Voice Chat (`chudcord-media`)**
  - Live `cpal` (WASAPI) audio capture & playback with device hot-switching and a real-time dBFS Mic Test meter.
  - Pure-Rust **RNNoise** (`nnnoiseless`) neural noise suppression + **RFC 6716 Opus** (`rusty-opus`, 48 kHz) over QUIC unreliable datagrams.
  - Voice Stage with live green speaking rings, nested sidebar voice participant trees, per-user volume & local mute, VAD / global Push-to-Talk (`Mouse4`/`Mouse5`/keyboard), and built-in chimes + custom `.wav`/`.ogg`/`.mp3` audio cues.

- **Screen & Window Sharing ("Go Live") with 2-Hop Peer Relay Tree**
  - Tabbed Monitor & Window source picker with live `xcap` thumbnails, 720p/1080p, 30/60 FPS, and optional **Windows WASAPI System Audio Loopback** (stereo Opus).
  - Pure-Rust SIMD **H.264** encoding & decoding (`rusty_h264`, zero-lookahead fast profile) with theater fullscreen & live FPS/bitrate/hop telemetry.
  - Opt-in **Watch Stream**: direct P2P for 1–3 viewers, automatic **2-hop peer-relay tree** for 4+ viewers so the broadcaster's upload stays bounded.

- **Deep Customization & Free Nitro-Grade Profiles (`chudcord-ui`)**
  - Built-in presets (**Obsidian Dark**, **OLED Pitch**, **Catppuccin Mocha**, **Nord Frost**, **Chud Light**), live color swatches, Cozy/Compact message density, corner radius/font/sidebar sliders, and `.toml` theme import/export.
  - Free Nitro-grade profiles: display name, static/animated avatars, profile banners, pronouns, bio, custom card accent colors, presence + custom status, and per-Space nicknames.
  - Grouped Markdown messages, inline image previews + lightbox zoom, Emoji Picker, live typing indicators, `Ctrl+K` Quick Switcher, Space Settings & Kick + **SpaceKey Epoch Rotation**.
  - Windows System Tray, native Windows 10/11 Toast Notifications, Start-on-Boot toggle, Global Hotkeys, and Root Identity Recovery Phrase + Argon2id encrypted backup/restore.

---

## Workspace Structure

```text
├── ARCHITECTURE.md           # Full technical architecture & protocol spec
├── Cargo.toml                # Cargo workspace manifest
└── crates/
    ├── chudcord-core/        # Cryptography, Ed25519 root/device identity, CRDT events, theme & config schemas
    ├── chudcord-storage/     # SQLite WAL + FTS5, BLAKE3 LRU blob cache, TOML config/themes
    ├── chudcord-net/         # Iroh P2P sync, blobs, QUIC voice datagrams, 2-hop video relay tree
    ├── chudcord-media/       # cpal WASAPI, pure-Rust Opus + RNNoise, xcap + pure-Rust H.264, rodio cues
    └── chudcord-ui/          # Native `iced` GPU desktop client + Windows tray/hotkeys/toasts
```

---

## Building & Running

Requires Rust (MSVC toolchain on Windows). Zero external C/CMake/NASM dependencies are needed.

```powershell
# Run automated tests (crypto, CRDT/FTS5, Opus+RNNoise, H.264, 2-hop relay tree, live 2-node Iroh P2P)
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
