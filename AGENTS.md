\# Project Rules: Serverless P2P Discord Clone (Rust)



\## Core Architecture

\- \*\*Zero Self-Hosted Servers:\*\* Never introduce a central backend, REST API server, hosted database, or required signaling server.

\- \*\*Networking Stack (Rust):\*\* Use \*\*Iroh\*\* (`iroh`, `iroh-gossip`, `iroh-blobs`, `iroh-docs`) or \*\*libp2p\*\* (QUIC + Kademlia DHT + GossipSub + AutoNAT/DCUtR) for peer discovery, NAT hole-punching, invite-ticket joining, CRDT state sync, and chunked P2P file transfers.

\- \*\*Voice, Video \& Screen Share:\*\* Use P2P WebRTC (`webrtc-rs` / `str0m`) or QUIC media streams with Opus audio and AV1/VP9/H.264 video—signaling must happen directly over the P2P gossip/control channel.

\- \*\*Local-First Persistence:\*\* Store all messages, guild state, roles, emojis, and media cache locally (SQLite via `sqlx`/`rusqlite` or `redb`), synced via CRDTs when peers reconnect.

\- \*\*Frontend Stack:\*\* Default to \*\*Tauri v2\*\* (100% Rust core for networking, crypto, storage, and media + lightweight HTML/CSS/TypeScript UI for pixel-accurate Discord styling). \*(Note: Swap this line to `GPUI` or `Dioxus` if you want zero web tech.)\*



\## 1:1 Discord Visual \& UX Fidelity

\- Match Discord's desktop layout precisely:

&#x20; 1. Leftmost \*\*Server Rail\*\* (72px wide, circular icons that morph to squircles on hover/active, pill indicators, DM icon at top, folder support).

&#x20; 2. \*\*Channel Sidebar\*\* (240px wide, guild banner/dropdown header, collapsible categories, `#` text / speaker voice / stage / forum channels, pinned bottom \*\*User Area\*\* with avatar, status badge, mute/deafen/settings icons, and active voice connection panel above it).

&#x20; 3. \*\*Main View\*\* (48px top header with channel topic, threads, pins, search bar, member list toggle; virtualized message list with grouped compact/cozy messages, hover action toolbar, replies, reactions, embeds, markdown/code blocks; bottom composer with `+` upload, GIF/sticker/emoji pickers).

&#x20; 4. Right \*\*Member List\*\* (240px wide, grouped by hoisted role with role colors and custom status/activity).

\- Match Discord's official color tokens (Ash/Dark, Onyx, and Light themes), spacing, border radii, typography (`gg sans` fallback to `Noto Sans` / `Inter`), context menus, and full-screen Settings modal.



\## Unlocked "Nitro" Features (Zero Paywalls)

Every feature below must be enabled natively for all users with no subscription checks:

\- \*\*Seamless Native Integration (Zero "Nitro" UI Branding):\*\* Every feature listed below must be built and presented as a completely standard, first-class control of the base app—as if subscriptions and "Nitro" never existed. Never display "Nitro", "unlocked", "free", "subscription", "paywall", upsell banners, or sparkle-gated sections anywhere in the UI.

\- \*\*Uploads \& Messaging:\*\* High-limit / unlimited (1GB+) P2P chunked file sharing via content-addressed blobs with resumable progress, 8,000-character message limit, unlimited (200+) servers, unlimited animated super reactions, full markdown, code blocks, replies, threads, and polls.

\- \*\*Streaming, Video \& Clips:\*\* 1080p 60fps \& 4K/Source resolution screen sharing and Go Live video calls with system audio capture, Custom Video Backgrounds (blur, presets, custom uploaded images), and Clips (hotkey rolling buffer capture of voice/stream moments dropped directly into chat).

\- \*\*Profiles \& Identity (Global + Per-Server):\*\* Animated avatars (GIF/APNG/WebP), animated profile banners, custom two-color gradient profile theme colors, Display Name Styles (custom fonts and gradient/animated text effects), Avatar Decorations, Profile Effects (animated overlays on open), Profile Frames (decorative card borders), Custom Typing Indicators (custom animation style and typing status text), and per-server profile overrides (nickname, avatar, banner, bio, theme, decoration, frame).

\- \*\*Expressions \& Audio:\*\* Custom static \& animated emojis and custom stickers usable globally across all servers/DMs (and in custom statuses), global P2P Soundboard usable across any voice channel, Personalized Entrance Sounds (auto-play user clip on voice join), and built-in Image Remix (crop/draw/text/sticker overlay before sending).

\- \*\*App Appearance \& Native Server Perks:\*\* Unified Themes (Light, Ash, Dark, Onyx, and all gradient color themes in one seamless selector), custom App Icons, and automatic 384kbps Opus audio, animated server icons, server banners, invite splash backgrounds, vanity invite tickets, custom role icons, and unlimited custom emoji/sticker/soundboard slots out of the box (zero boost tiers).



\## Engineering \& Verification Constraints

\- \*\*No Fake Stubs:\*\* Do not fake P2P sync with hardcoded mock arrays or `localStorage`-only illusions unless explicitly building a UI-only milestone; clearly flag any temporary stub in the implementation plan.

\- \*\*Security:\*\* Ed25519 keypairs for user identity (no email/password server), end-to-end encryption for DMs and private guilds.

\- \*\*Verification Loop:\*\* After every milestone, run `cargo check --workspace`, `cargo test --workspace`, and verify the live UI via `/browser` (or launching the desktop window) before reporting completion.

