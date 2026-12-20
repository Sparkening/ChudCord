import { Channel as TauriChannel, invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  PERMISSIONS,
  type AppConfig,
  type AttachmentRef,
  type AudioDevicesList,
  type AudioLevelEvent,
  type BlobProgressEvent,
  type BootstrapState,
  type CameraDeviceInfo,
  type CaptureSourceInfo,
  type Channel,
  type ChannelKind,
  type ChatMessage,
  type CustomEmoji,
  type CustomSticker,
  type GuildRole,
  type Poll,
  type PollOption,
  type PresenceEventPayload,
  type SavedClipInfo,
  type SoundboardClip,
  type SoundboardPlayedEvent,
  type Space,
  type SpaceMemberProfile,
  type SpaceSnapshot,
  type SpaceSyncedPayload,
  type StagedAttachment,
  type TypingEventPayload,
  type UserProfile,
  type VoiceStatePayload,
} from "./types";

export function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export function blobUrl(hash: string | null | undefined, revision?: number): string | null {
  if (!hash) return null;
  if (hash.startsWith("http") || hash.startsWith("data:") || hash.startsWith("blob:")) return hash;
  const suffix = revision ? `?v=${revision}` : "";
  return `chudblob://localhost/${hash}${suffix}`;
}

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let value = bytes / 1024;
  let u = 0;
  while (value >= 1024 && u < units.length - 1) {
    value /= 1024;
    u++;
  }
  return `${value >= 100 ? value.toFixed(0) : value.toFixed(value >= 10 ? 1 : 2)} ${units[u]}`;
}

export function rgbHex(colorRgb: number): string {
  return `#${(colorRgb & 0xffffff).toString(16).padStart(6, "0")}`;
}

export function initials(name: string): string {
  const words = name.trim().split(/\s+/).filter(Boolean);
  if (words.length === 0) return "?";
  if (words.length === 1) return words[0].slice(0, 2).toUpperCase();
  return (words[0][0] + words[1][0]).toUpperCase();
}

export function avatarColor(seed: string): string {
  const palette = [
    "#5865f2",
    "#eb459e",
    "#3ba55d",
    "#faa61a",
    "#ed4245",
    "#00a8fc",
    "#9b59b6",
    "#1abc9c",
  ];
  let hash = 0;
  for (let i = 0; i < seed.length; i++) {
    hash = (hash * 31 + seed.charCodeAt(i)) | 0;
  }
  return palette[Math.abs(hash) % palette.length];
}

export function formatTime(ms: number): string {
  const d = new Date(ms);
  return d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
}

export function formatDateDivider(ms: number): string {
  const d = new Date(ms);
  return d.toLocaleDateString([], {
    day: "numeric",
    month: "long",
    year: "numeric",
  });
}

// =============================================================================
// Phase 2 browser preview fixture (used ONLY when !isTauri(), e.g. Vite /browser QA).
// Inside the Tauri desktop app, ALL reads/writes go straight to Rust SQLite + Ed25519!
// Never uses localStorage.
// =============================================================================
function buildBrowserPreviewState(): {
  bootstrap: BootstrapState;
  snapshots: Record<string, SpaceSnapshot>;
} {
  const now = Date.now();
  const me = "ed25519-chudmaxxer";
  const fynn = "ed25519-fynn";
  const snazzy = "ed25519-snazzy";
  const kotti = "ed25519-kotti";
  const vahid = "ed25519-vahid";
  const jammo = "ed25519-jammo";

  const profiles: Record<string, UserProfile> = {
    [me]: {
      user_id: me,
      display_name: "Chudmaxxer",
      handle: "mika.raw",
      avatar_blob: null,
      avatar_mime: null,
      banner_blob: null,
      banner_color: "#f2f3f5",
      bio: 'Your hand is cold, mine burns like fire. How blind you are, Nastenka!"\n— Fyodor Dostoevsky, White Nights',
      pronouns: "mokō",
      accent_primary: "#5865f2",
      accent_secondary: "#eb459e",
      presence: "Online",
      custom_status_text: "Nothing EVER happens",
      custom_status_emoji: "",
      avatar_decoration: "aurora-ring",
      profile_effect: null,
      display_name_style: "aurora-grad",
      profile_frame: "midnight-glow",
      typing_style: "dots",
      custom_typing_text: null,
      updated_at_ms: now,
      guild_tag: "1UP",
    },
    [fynn]: {
      user_id: fynn,
      display_name: "Fynn",
      handle: "mrgrimmyeet",
      avatar_blob: null,
      avatar_mime: null,
      banner_blob: null,
      banner_color: "#1a1b1f",
      bio: "Working Student — Strategic Logistic Operations\n\nDo you have 1 minute for God?",
      pronouns: "",
      accent_primary: "#23a55a",
      accent_secondary: "#5865f2",
      presence: "Online",
      custom_status_text: "",
      custom_status_emoji: "",
      avatar_decoration: null,
      profile_effect: null,
      display_name_style: null,
      profile_frame: null,
      typing_style: "wave",
      custom_typing_text: null,
      updated_at_ms: now,
      guild_tag: "FICS",
    },
    [snazzy]: {
      user_id: snazzy,
      display_name: "snazzymacaroni",
      handle: "snazzy.gg",
      avatar_blob: null,
      avatar_mime: null,
      banner_blob: null,
      banner_color: "#3b82f6",
      bio: "Crosshair X enjoyer & Rust audio tinkerer.",
      pronouns: "",
      accent_primary: "#3b82f6",
      accent_secondary: "#06b6d4",
      presence: "Idle",
      custom_status_text: "",
      custom_status_emoji: "",
      avatar_decoration: null,
      profile_effect: null,
      display_name_style: null,
      profile_frame: null,
      typing_style: "dots",
      custom_typing_text: null,
      updated_at_ms: now,
      activity: "Playing Crosshair X",
    },
    [kotti]: {
      user_id: kotti,
      display_name: "kotti",
      handle: "kotti.moon",
      avatar_blob: null,
      avatar_mime: null,
      banner_blob: null,
      banner_color: "#9b59b6",
      bio: "Night owl.",
      pronouns: "",
      accent_primary: "#9b59b6",
      accent_secondary: "#eb459e",
      presence: "Online",
      custom_status_text: "Compiling shaders",
      custom_status_emoji: "",
      avatar_decoration: "cyber-halo",
      profile_effect: null,
      display_name_style: "cyber-mono",
      profile_frame: null,
      typing_style: "bars",
      custom_typing_text: null,
      updated_at_ms: now,
      guild_tag: "moon",
    },
    [vahid]: {
      user_id: vahid,
      display_name: "Vahid",
      handle: "vahid.rage",
      avatar_blob: null,
      avatar_mime: null,
      banner_blob: null,
      banner_color: "#ed4245",
      bio: "4K60 screen share tester.",
      pronouns: "",
      accent_primary: "#ed4245",
      accent_secondary: "#faa61a",
      presence: "DoNotDisturb",
      custom_status_text: "",
      custom_status_emoji: "",
      avatar_decoration: null,
      profile_effect: null,
      display_name_style: null,
      profile_frame: null,
      typing_style: "dots",
      custom_typing_text: null,
      updated_at_ms: now,
      guild_tag: "RAGE",
    },
    [jammo]: {
      user_id: jammo,
      display_name: "Jammo",
      handle: "jammo.mdm",
      avatar_blob: null,
      avatar_mime: null,
      banner_blob: null,
      banner_color: "#57f287",
      bio: "Offline for now.",
      pronouns: "",
      accent_primary: "#57f287",
      accent_secondary: "#5865f2",
      presence: "Offline",
      custom_status_text: "",
      custom_status_emoji: "",
      avatar_decoration: null,
      profile_effect: null,
      display_name_style: null,
      profile_frame: null,
      typing_style: "dots",
      custom_typing_text: null,
      updated_at_ms: now,
      guild_tag: "MDM",
    },
  };

  const spaces: Space[] = [
    {
      id: "sp-hq",
      name: "ChudCord HQ",
      description: "Serverless P2P Discord clone built in Rust + Iroh QUIC.",
      icon_blob: null,
      banner_blob: null,
      splash_blob: null,
      vanity_slug: "chudcord",
      owner_id: me,
      is_dm: false,
      is_group_dm: false,
      dm_peer_id: null,
      current_epoch: 1,
      created_at_ms: now - 86400000 * 30,
      accent: "#5865f2",
      unread: 16,
    },
    {
      id: "sp-rust",
      name: "Rust Lab",
      description: "Tile-Delta 4K60 & 384kbps Opus benchmarks.",
      icon_blob: null,
      banner_blob: null,
      splash_blob: null,
      vanity_slug: "rust-lab",
      owner_id: me,
      is_dm: false,
      is_group_dm: false,
      dm_peer_id: null,
      current_epoch: 1,
      created_at_ms: now - 86400000 * 14,
      accent: "#e67e22",
      unread: 1,
    },
    {
      id: "sp-dino",
      name: "Dinonugget Gang",
      description: "Late night voice & gaming.",
      icon_blob: null,
      banner_blob: null,
      splash_blob: null,
      vanity_slug: "dino",
      owner_id: fynn,
      is_dm: false,
      is_group_dm: false,
      dm_peer_id: null,
      current_epoch: 1,
      created_at_ms: now - 86400000 * 7,
      accent: "#23a55a",
      unread: 3,
    },
    {
      id: "dm-fynn",
      name: "Fynn",
      description: "Direct Message",
      icon_blob: null,
      banner_blob: null,
      splash_blob: null,
      vanity_slug: null,
      owner_id: me,
      is_dm: true,
      is_group_dm: false,
      dm_peer_id: fynn,
      current_epoch: 1,
      created_at_ms: now - 86400000 * 5,
    },
    {
      id: "dm-kotti",
      name: "kotti",
      description: "Direct Message",
      icon_blob: null,
      banner_blob: null,
      splash_blob: null,
      vanity_slug: null,
      owner_id: me,
      is_dm: true,
      is_group_dm: false,
      dm_peer_id: kotti,
      current_epoch: 1,
      created_at_ms: now - 86400000 * 3,
    },
    {
      id: "gdm-squad",
      name: "Nagimazino, kotti, DownplayZ0",
      description: "Encrypted Group DM",
      icon_blob: null,
      banner_blob: null,
      splash_blob: null,
      vanity_slug: null,
      owner_id: me,
      is_dm: true,
      is_group_dm: true,
      dm_peer_id: null,
      current_epoch: 1,
      created_at_ms: now - 86400000 * 2,
      member_count: 4,
    },
  ];

  const snapshots: Record<string, SpaceSnapshot> = {
    "sp-hq": {
      roles: [
        {
          id: "r-founder",
          space_id: "sp-hq",
          name: "Founders",
          color_rgb: 0xff73fa,
          hoisted: true,
          position: 30,
          permissions: 1 << 31,
          mentionable: true,
        },
        {
          id: "r-core",
          space_id: "sp-hq",
          name: "Core Engineers",
          color_rgb: 0x3ba55d,
          hoisted: true,
          position: 20,
          permissions: 0b111111111111,
          mentionable: true,
        },
        {
          id: "r-p2p",
          space_id: "sp-hq",
          name: "P2P Testers",
          color_rgb: 0x00a8fc,
          hoisted: true,
          position: 10,
          permissions: 0b1111111,
          mentionable: true,
        },
      ],
      channels: [
        { id: "c-gen", space_id: "sp-hq", name: "general", topic: "Serverless P2P Rust HQ", kind: "Text", position: 0, category_id: "cat-text", parent_channel_id: null, bitrate_kbps: 96 },
        { id: "c-rel", space_id: "sp-hq", name: "releases", topic: "Phase milestones & benchmarks", kind: "Text", position: 1, category_id: "cat-text", parent_channel_id: null, bitrate_kbps: 96, unread: true },
        { id: "c-media", space_id: "sp-hq", name: "media-and-links", topic: "500MB+ resumable BLAKE3 P2P file drops", kind: "Text", position: 2, category_id: "cat-text", parent_channel_id: null, bitrate_kbps: 96 },
        { id: "c-lounge", space_id: "sp-hq", name: "Lounge", topic: "384 kbps stereo Opus voice", kind: "Voice", position: 0, category_id: "cat-voice", parent_channel_id: null, bitrate_kbps: 384 },
        { id: "c-stream", space_id: "sp-hq", name: "4K60 Stream Lab", topic: "Tile-Delta SIMD screen share", kind: "Voice", position: 1, category_id: "cat-voice", parent_channel_id: null, bitrate_kbps: 384 },
        { id: "c-stage", space_id: "sp-hq", name: "town-hall", topic: "Serverless stage", kind: "Stage", position: 0, category_id: "cat-sf", parent_channel_id: null, bitrate_kbps: 256 },
        { id: "c-forum", space_id: "sp-hq", name: "feature-ideas", topic: "Threads & feedback", kind: "Forum", position: 1, category_id: "cat-sf", parent_channel_id: null, bitrate_kbps: 96 },
      ],
      members: [
        { space_id: "sp-hq", user_id: me, role: "Owner", nickname: null, space_avatar_blob: null, space_banner_blob: null, space_bio: null, space_avatar_decoration: null, space_profile_frame: null, custom_role_ids: ["r-founder"], x25519_public: null, endpoint_hint: null, joined_at_ms: now - 86400000 * 30 },
        { space_id: "sp-hq", user_id: fynn, role: "Admin", nickname: null, space_avatar_blob: null, space_banner_blob: null, space_bio: null, space_avatar_decoration: null, space_profile_frame: null, custom_role_ids: ["r-core"], x25519_public: null, endpoint_hint: null, joined_at_ms: now - 86400000 * 25 },
        { space_id: "sp-hq", user_id: kotti, role: "Member", nickname: null, space_avatar_blob: null, space_banner_blob: null, space_bio: null, space_avatar_decoration: null, space_profile_frame: null, custom_role_ids: ["r-core"], x25519_public: null, endpoint_hint: null, joined_at_ms: now - 86400000 * 20 },
        { space_id: "sp-hq", user_id: snazzy, role: "Member", nickname: null, space_avatar_blob: null, space_banner_blob: null, space_bio: null, space_avatar_decoration: null, space_profile_frame: null, custom_role_ids: ["r-p2p"], x25519_public: null, endpoint_hint: null, joined_at_ms: now - 86400000 * 15 },
        { space_id: "sp-hq", user_id: vahid, role: "Member", nickname: null, space_avatar_blob: null, space_banner_blob: null, space_bio: null, space_avatar_decoration: null, space_profile_frame: null, custom_role_ids: ["r-p2p"], x25519_public: null, endpoint_hint: null, joined_at_ms: now - 86400000 * 10 },
        { space_id: "sp-hq", user_id: jammo, role: "Member", nickname: null, space_avatar_blob: null, space_banner_blob: null, space_bio: null, space_avatar_decoration: null, space_profile_frame: null, custom_role_ids: [], x25519_public: null, endpoint_hint: null, joined_at_ms: now - 86400000 * 8 },
      ],
      messages: {
        "c-gen": [
          {
            id: "m-1",
            space_id: "sp-hq",
            channel_id: "c-gen",
            author_id: fynn,
            content: "Just switched the desktop shell to **Tauri v2 + React/TS/CSS** backed by our existing Rust `iroh` + `rusqlite` workspace. Completely serverless and local-first.",
            reply_to: null,
            attachments: [],
            reactions: { "🔥": [me, kotti, snazzy], "🚀": [me, fynn] },
            super_reactions: { "⚡": [me, fynn] },
            pinned: true,
            thread_id: null,
            poll_id: null,
            created_at_ms: now - 3600000 * 2,
            edited_at_ms: null,
            deleted: false,
          },
          {
            id: "m-2",
            space_id: "sp-hq",
            channel_id: "c-gen",
            author_id: fynn,
            content: "Custom colour themes, app icons, animated GIF avatars, and **384 kbps Opus** audio are all built right into Settings. Try pressing `Ctrl+K` or opening **Settings → Appearance**!",
            reply_to: null,
            attachments: [],
            reactions: {},
            super_reactions: {},
            pinned: false,
            thread_id: null,
            poll_id: null,
            created_at_ms: now - 3600000 * 2 + 45000,
            edited_at_ms: null,
            deleted: false,
          },
          {
            id: "m-3",
            space_id: "sp-hq",
            channel_id: "c-gen",
            author_id: me,
            content: "Here's the streaming BLAKE3 chunk verifier from Phase 1 — supports 500MB+ resumable P2P drops without blowing up RAM:\n```rust\nlet total_chunks = chunk_count(total_bytes, DEFAULT_CHUNK_SIZE);\nstore_b.write_partial_chunk(&hash, idx, DEFAULT_CHUNK_SIZE, &chunk)?;\nstore_b.finalize_partial(&hash, total_bytes)?;\n```\nAnd spoiler test: ||zero servers required, ever||",
            reply_to: "m-1",
            attachments: [],
            reactions: { "💜": [fynn, kotti] },
            super_reactions: {},
            pinned: false,
            thread_id: null,
            poll_id: null,
            created_at_ms: now - 1800000,
            edited_at_ms: now - 1700000,
            deleted: false,
            embed: {
              provider: "GitHub",
              title: "Sparkening/ChudCord — Serverless Rust Discord Clone",
              description: "Ed25519 identity, XChaCha20-Poly1305 SpaceKeys, Iroh QUIC hole-punching, SQLite WAL + FTS5, DXGI 4K60 screen share.",
              url: "https://github.com/Sparkening/ChudCord",
              color: "#5865f2",
            },
          },
          {
            id: "m-4",
            space_id: "sp-hq",
            channel_id: "c-gen",
            author_id: kotti,
            content: "The hover toolbar, role-colored member list, and thought-bubble profile popout look ridiculously crisp at `1440×900`. :party_blob: :rust_spin:",
            reply_to: null,
            attachments: [
              {
                hash: "data:image/svg+xml;utf8," + encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="640" height="320" viewBox="0 0 640 320"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="#5865f2"/><stop offset="50%" stop-color="#9b59b6"/><stop offset="100%" stop-color="#eb459e"/></linearGradient></defs><rect width="640" height="320" rx="18" fill="url(#g)"/><circle cx="520" cy="70" r="95" fill="rgba(255,255,255,0.12)"/><circle cx="110" cy="270" r="120" fill="rgba(0,0,0,0.18)"/><text x="44" y="138" fill="#ffffff" font-family="Inter,sans-serif" font-size="38" font-weight="800">ChudCord P2P Capture</text><text x="44" y="182" fill="rgba(255,255,255,0.88)" font-family="Inter,sans-serif" font-size="20">Zero servers · 256 KiB BLAKE3 chunks · Remix ready</text><rect x="44" y="218" width="168" height="38" rx="19" fill="rgba(0,0,0,0.32)"/><text x="66" y="243" fill="#fff" font-family="monospace" font-size="16" font-weight="700">4K 60 FPS</text></svg>`),
                filename: "chudcord-preview-card.png",
                mime: "image/png",
                size_bytes: 284120,
              },
              {
                hash: "preview-large-archive-1p24gb",
                filename: "chudcord-4k60-capture-pack.tar.zst",
                mime: "application/zstd",
                size_bytes: 1331439861,
              },
            ],
            reactions: { "✅": [me], ":party_blob:": [me, fynn] },
            super_reactions: {},
            pinned: false,
            thread_id: null,
            poll_id: null,
            created_at_ms: now - 420000,
            edited_at_ms: null,
            deleted: false,
          },
        ],
        "c-rel": [
          {
            id: "m-r1",
            space_id: "sp-hq",
            channel_id: "c-rel",
            author_id: me,
            content: "**Phase 1 Complete** — `chudcord-core` + `chudcord-storage` SQLite v2 migration & 256 KiB streaming `BlobStore` (15/15 Rust tests green).",
            reply_to: null,
            attachments: [],
            reactions: { "🎉": [fynn, snazzy] },
            super_reactions: {},
            pinned: true,
            thread_id: null,
            poll_id: null,
            created_at_ms: now - 5400000,
            edited_at_ms: null,
            deleted: false,
          },
        ],
        "c-media": [],
      },
      pinned_messages: {
        "c-gen": [
          {
            id: "m-1",
            space_id: "sp-hq",
            channel_id: "c-gen",
            author_id: fynn,
            content: "Just switched the desktop shell to **Tauri v2 + React/TS/CSS** backed by our existing Rust `iroh` + `rusqlite` workspace. Completely serverless and local-first.",
            reply_to: null,
            attachments: [],
            reactions: { "🔥": [me, kotti, snazzy] },
            super_reactions: { "⚡": [me, fynn] },
            pinned: true,
            thread_id: null,
            poll_id: null,
            created_at_ms: now - 3600000 * 2,
            edited_at_ms: null,
            deleted: false,
          },
        ],
        "c-rel": [],
        "c-media": [],
      },
      polls: {
        "c-gen": [
          {
            id: "poll-demo-1",
            space_id: "sp-hq",
            channel_id: "c-gen",
            message_id: "m-4",
            question: "Which codec profile should we benchmark next?",
            options: [
              { text: "Opus 384 kbps Stereo", emoji: "🎧" },
              { text: "4K60 Tile-Delta SIMD", emoji: "🖥️" },
              { text: "Resumable 1 GB+ Chunks", emoji: "📦" },
            ],
            allow_multiselect: false,
            expires_at_ms: now + 86400000,
            closed: false,
            created_at_ms: now - 300000,
            votes: { "0": [me, fynn], "1": [kotti] },
          },
        ],
        "c-rel": [],
        "c-media": [],
      },
      my_permissions: PERMISSIONS.ADMINISTRATOR,
    },
    "dm-fynn": {
      roles: [],
      channels: [
        { id: "dm-c-fynn", space_id: "dm-fynn", name: "Fynn", topic: "End-to-end encrypted direct message", kind: "Text", position: 0, category_id: null, parent_channel_id: null, bitrate_kbps: 96 },
      ],
      members: [
        { space_id: "dm-fynn", user_id: me, role: "Owner", nickname: null, space_avatar_blob: null, space_banner_blob: null, space_bio: null, space_avatar_decoration: null, space_profile_frame: null, custom_role_ids: [], x25519_public: null, endpoint_hint: null, joined_at_ms: now - 86400000 * 5 },
        { space_id: "dm-fynn", user_id: fynn, role: "Member", nickname: null, space_avatar_blob: null, space_banner_blob: null, space_bio: null, space_avatar_decoration: null, space_profile_frame: null, custom_role_ids: [], x25519_public: null, endpoint_hint: null, joined_at_ms: now - 86400000 * 5 },
      ],
      messages: {
        "dm-c-fynn": [
          {
            id: "dm-m1",
            space_id: "dm-fynn",
            channel_id: "dm-c-fynn",
            author_id: fynn,
            content: "https://github.com/Sparkening/ChudCord/tags",
            reply_to: null,
            attachments: [],
            reactions: {},
            super_reactions: {},
            pinned: false,
            thread_id: null,
            poll_id: null,
            created_at_ms: now - 1200000,
            edited_at_ms: null,
            deleted: false,
            embed: {
              provider: "GitHub",
              title: "Tags · Sparkening/ChudCord",
              description: "A serverless Discord clone built in Rust. Local-first SQLite, E2EE DMs, 4K60 screen share, and 384 kbps Opus voice.",
              url: "https://github.com/Sparkening/ChudCord/tags",
              color: "#5865f2",
            },
          },
          {
            id: "dm-m2",
            space_id: "dm-fynn",
            channel_id: "dm-c-fynn",
            author_id: fynn,
            content: "zocker",
            reply_to: null,
            attachments: [],
            reactions: {},
            super_reactions: {},
            pinned: false,
            thread_id: null,
            poll_id: null,
            created_at_ms: now - 1100000,
            edited_at_ms: null,
            deleted: false,
          },
          {
            id: "dm-m3",
            space_id: "dm-fynn",
            channel_id: "dm-c-fynn",
            author_id: me,
            content: "Hop into Lounge when you're ready — testing 384 kbps Opus + Phase 2 UI parity.",
            reply_to: null,
            attachments: [],
            reactions: { "👍": [fynn] },
            super_reactions: {},
            pinned: false,
            thread_id: null,
            poll_id: null,
            created_at_ms: now - 600000,
            edited_at_ms: null,
            deleted: false,
          },
        ],
      },
      pinned_messages: { "dm-c-fynn": [] },
      polls: { "dm-c-fynn": [] },
      my_permissions: PERMISSIONS.DEFAULT_MEMBER_PERMISSIONS | PERMISSIONS.MANAGE_MESSAGES,
    },
  };

  // Attach poll_id to demo poll starter message
  if (snapshots["sp-hq"]?.messages["c-gen"]?.[3]) {
    snapshots["sp-hq"].messages["c-gen"][3].poll_id = "poll-demo-1";
  }

  // Provide minimal snapshot for other guilds/DMs so clicking them works smoothly
  for (const sp of spaces) {
    if (!snapshots[sp.id]) {
      snapshots[sp.id] = {
        roles: [],
        channels: [
          {
            id: `ch-${sp.id}-gen`,
            space_id: sp.id,
            name: sp.is_dm ? sp.name : "general",
            topic: sp.description,
            kind: "Text",
            position: 0,
            category_id: sp.is_dm ? null : "cat-text",
            parent_channel_id: null,
            bitrate_kbps: 96,
          },
          ...(sp.is_dm
            ? []
            : [
                {
                  id: `ch-${sp.id}-vc`,
                  space_id: sp.id,
                  name: "Free for all #1",
                  topic: "Voice",
                  kind: "Voice" as ChannelKind,
                  position: 0,
                  category_id: "cat-voice",
                  parent_channel_id: null,
                  bitrate_kbps: 384,
                },
              ]),
        ],
        members: [
          { space_id: sp.id, user_id: me, role: "Owner", nickname: null, space_avatar_blob: null, space_banner_blob: null, space_bio: null, space_avatar_decoration: null, space_profile_frame: null, custom_role_ids: [], x25519_public: null, endpoint_hint: null, joined_at_ms: now },
          { space_id: sp.id, user_id: fynn, role: "Member", nickname: null, space_avatar_blob: null, space_banner_blob: null, space_bio: null, space_avatar_decoration: null, space_profile_frame: null, custom_role_ids: [], x25519_public: null, endpoint_hint: null, joined_at_ms: now },
        ],
        messages: {
          [`ch-${sp.id}-gen`]: [],
        },
        pinned_messages: { [`ch-${sp.id}-gen`]: [] },
        polls: { [`ch-${sp.id}-gen`]: [] },
        my_permissions: PERMISSIONS.ADMINISTRATOR,
      };
    }
  }

  const config: AppConfig = {
    active_theme: "dark",
    audio: {
      input_device: "Default Microphone (WASAPI)",
      output_device: "Default Headphones (WASAPI)",
      input_volume: 1.0,
      output_volume: 1.0,
      stream_volume: 0.85,
      vad_threshold_db: -42,
      push_to_talk: false,
      rnnoise_enabled: true,
      opus_bitrate_kbps: 384,
      entrance_sound: "chime",
      server_entrance_sounds: {},
    },
    video: {
      preferred_height: 2160,
      preferred_fps: 60,
      hardware_encoding: true,
      capture_system_audio: true,
      video_background: "blur",
      custom_background_blob: null,
      preferred_camera_index: 0,
      clips_enabled: true,
      clip_buffer_secs: 60,
    },
    keybinds: {
      toggle_mute: "Ctrl+Shift+M",
      toggle_deafen: "Ctrl+Shift+D",
      push_to_talk: "Mouse4",
      quick_switcher: "Ctrl+K",
      search_messages: "Ctrl+F",
      save_clip: "Alt+C",
    },
    general: {
      minimize_to_tray: true,
      start_on_boot: false,
      desktop_notifications: true,
      custom_sounds_enabled: true,
      show_member_list: true,
      reduced_motion: false,
    },
    registered_games: [
      { name: "Hytale", process_name: "hytale.exe", enabled: true, last_played_ms: now - 3600000 * 14, verified: true },
      { name: "Minecraft", process_name: "javaw.exe", enabled: true, last_played_ms: now - 3600000 * 14, verified: true },
      { name: "VALORANT", process_name: "VALORANT-Win64-Shipping.exe", enabled: true, last_played_ms: now - 3600000 * 14, verified: true },
      { name: "HELLDIVERS 2", process_name: "helldivers2.exe", enabled: true, last_played_ms: now - 86400000 * 4, verified: true },
      { name: "Bloons TD 6", process_name: "BloonsTD6.exe", enabled: true, last_played_ms: now - 86400000 * 4, verified: true },
      { name: "Path of Exile 2", process_name: "PathOfExile.exe", enabled: true, last_played_ms: now - 86400000 * 4, verified: true },
      { name: "Cyberpunk 2077", process_name: "Cyberpunk2077.exe", enabled: true, last_played_ms: now - 86400000 * 8, verified: true },
    ],
    profile_widgets: {
      favourite_game: "Minecraft",
      favourite_tags: ["Better than you", "Love it", "Open to play"],
      liked_games: ["Bloons TD 6", "Minecraft", "VALORANT"],
      wishlist_games: ["Hytale"],
      connections: [
        { service: "Spotify", label: "Mika" },
        { service: "X", label: "SehrKuhlerJunge" },
        { service: "Riot", label: "mika#hachi" },
      ],
      show_activity_status: true,
    },
  };

  const mkEmojiSvg = (bg1: string, bg2: string, glyph: string, pulse = false) =>
    "data:image/svg+xml;utf8," +
    encodeURIComponent(
      `<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 64 64"><defs><linearGradient id="e" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="${bg1}"/><stop offset="100%" stop-color="${bg2}"/></linearGradient></defs><rect x="4" y="4" width="56" height="56" rx="18" fill="url(#e)">${pulse ? '<animateTransform attributeName="transform" type="rotate" from="0 32 32" to="360 32 32" dur="3.5s" repeatCount="indefinite"/>' : ""}</rect><text x="32" y="41" text-anchor="middle" font-size="28">${glyph}</text></svg>`
    );

  const custom_emojis: CustomEmoji[] = [
    { id: "ce-1", space_id: "sp-hq", name: "party_blob", blob_hash: mkEmojiSvg("#ec4899", "#8b5cf6", "🎉", true), mime: "image/gif", animated: true, created_by: me, created_at_ms: now - 86400000 * 5 },
    { id: "ce-2", space_id: "sp-hq", name: "rust_spin", blob_hash: mkEmojiSvg("#f97316", "#ea580c", "🦀", true), mime: "image/gif", animated: true, created_by: fynn, created_at_ms: now - 86400000 * 4 },
    { id: "ce-3", space_id: "sp-hq", name: "chud_crown", blob_hash: mkEmojiSvg("#5865f2", "#3b82f6", "👑", false), mime: "image/png", animated: false, created_by: me, created_at_ms: now - 86400000 * 3 },
    { id: "ce-4", space_id: "sp-hq", name: "zero_srv", blob_hash: mkEmojiSvg("#10b981", "#059669", "🛡️", false), mime: "image/png", animated: false, created_by: kotti, created_at_ms: now - 86400000 * 2 },
    { id: "ce-5", space_id: "sp-rust", name: "quic_bolt", blob_hash: mkEmojiSvg("#6366f1", "#a855f7", "⚡", true), mime: "image/webp", animated: true, created_by: fynn, created_at_ms: now - 86400000 * 2 },
    { id: "ce-6", space_id: "sp-rust", name: "blake_ok", blob_hash: mkEmojiSvg("#0ea5e9", "#22d3ee", "🔷", false), mime: "image/png", animated: false, created_by: me, created_at_ms: now - 86400000 },
  ];

  const custom_stickers: CustomSticker[] = [
    { id: "cs-1", space_id: "sp-hq", name: "Ship It", description: "Deploy serverless builds", tags: "ship,rocket", blob_hash: mkEmojiSvg("#5865f2", "#eb459e", "🚀", true), mime: "image/gif", animated: true, created_by: me, created_at_ms: now - 86400000 * 3 },
    { id: "cs-2", space_id: "sp-hq", name: "Big Brain", description: "CRDT HLC convergence", tags: "brain,crdt", blob_hash: mkEmojiSvg("#22c55e", "#06b6d4", "🧠", false), mime: "image/png", animated: false, created_by: fynn, created_at_ms: now - 86400000 * 2 },
    { id: "cs-3", space_id: "sp-rust", name: "Ferris Vibe", description: "Fearless concurrency", tags: "rust,crab", blob_hash: mkEmojiSvg("#f97316", "#facc15", "🦀", true), mime: "image/webp", animated: true, created_by: kotti, created_at_ms: now - 86400000 * 2 },
    { id: "cs-4", space_id: "sp-rust", name: "Zero Lag", description: "4K60 SIMD frames", tags: "stream,4k", blob_hash: mkEmojiSvg("#8b5cf6", "#ec4899", "📺", false), mime: "image/png", animated: false, created_by: me, created_at_ms: now - 86400000 },
  ];

  const soundboard_clips: SoundboardClip[] = [
    { id: "sb-1", space_id: "sp-hq", name: "Quic Horn", emoji: "📯", blob_hash: "preview-sb-horn", mime: "audio/wav", duration_ms: 820, volume_pct: 100, created_by: me, created_at_ms: now - 86400000 * 3 },
    { id: "sb-2", space_id: "sp-hq", name: "Nice Shot", emoji: "🎯", blob_hash: "preview-sb-nice", mime: "audio/ogg", duration_ms: 640, volume_pct: 95, created_by: fynn, created_at_ms: now - 86400000 * 2 },
    { id: "sb-3", space_id: "sp-hq", name: "Vine Boom", emoji: "💥", blob_hash: "preview-sb-boom", mime: "audio/mpeg", duration_ms: 1120, volume_pct: 110, created_by: kotti, created_at_ms: now - 86400000 * 2 },
    { id: "sb-4", space_id: "sp-rust", name: "Crab Rave", emoji: "🦀", blob_hash: "preview-sb-crab", mime: "audio/ogg", duration_ms: 1850, volume_pct: 90, created_by: fynn, created_at_ms: now - 86400000 },
    { id: "sb-5", space_id: "sp-rust", name: "Zero Lag", emoji: "⚡", blob_hash: "preview-sb-zap", mime: "audio/wav", duration_ms: 520, volume_pct: 100, created_by: me, created_at_ms: now - 86400000 },
    { id: "sb-6", space_id: "sp-dino", name: "GG EZ", emoji: "🏆", blob_hash: "preview-sb-gg", mime: "audio/wav", duration_ms: 710, volume_pct: 100, created_by: snazzy, created_at_ms: now - 3600000 * 6 },
  ];

  return {
    bootstrap: {
      user_id: me,
      device_id: "device-preview-ed25519",
      profile: profiles[me],
      config,
      spaces,
      folders: [
        {
          id: "folder-dev",
          name: "Dev & Squad",
          color_rgb: 0x5865f2,
          position: 0,
          space_ids: ["sp-rust", "sp-dino"],
        },
      ],
      profiles,
      custom_emojis,
      custom_stickers,
      soundboard_clips,
      active_transfers: [],
    },
    snapshots,
  };
}

let previewStore: ReturnType<typeof buildBrowserPreviewState> | null = null;
function getPreviewStore() {
  if (!previewStore) previewStore = buildBrowserPreviewState();
  return previewStore;
}

export async function apiBootstrap(): Promise<BootstrapState> {
  if (isTauri()) return invoke<BootstrapState>("get_bootstrap_state");
  return structuredClone(getPreviewStore().bootstrap);
}

export async function apiSpaceSnapshot(spaceId: string): Promise<SpaceSnapshot> {
  if (isTauri()) return invoke<SpaceSnapshot>("get_space_snapshot", { spaceId });
  const store = getPreviewStore();
  return structuredClone(
    store.snapshots[spaceId] ?? {
      roles: [],
      channels: [],
      members: [],
      messages: {},
      pinned_messages: {},
    }
  );
}

export async function apiSendMessage(
  spaceId: string,
  channelId: string,
  content: string,
  replyTo: string | null,
  attachments?: AttachmentRef[]
): Promise<ChatMessage> {
  if (isTauri()) {
    return invoke<ChatMessage>("send_message_local", {
      spaceId,
      channelId,
      content,
      replyTo,
      attachments: attachments ?? null,
    });
  }
  const store = getPreviewStore();
  const msg: ChatMessage = {
    id: `m-${Date.now()}`,
    space_id: spaceId,
    channel_id: channelId,
    author_id: store.bootstrap.user_id,
    content: content.trim(),
    reply_to: replyTo,
    attachments: attachments ?? [],
    reactions: {},
    super_reactions: {},
    pinned: false,
    thread_id: null,
    poll_id: null,
    created_at_ms: Date.now(),
    edited_at_ms: null,
    deleted: false,
  };
  const snap = store.snapshots[spaceId];
  if (snap) {
    snap.messages[channelId] = [...(snap.messages[channelId] ?? []), msg];
  }
  return structuredClone(msg);
}

export async function apiToggleReaction(
  spaceId: string,
  messageId: string,
  emoji: string,
  isSuper: boolean
): Promise<void> {
  if (isTauri()) {
    return invoke("toggle_reaction_local", { spaceId, messageId, emoji, isSuper });
  }
  const store = getPreviewStore();
  const me = store.bootstrap.user_id;
  const snap = store.snapshots[spaceId];
  if (!snap) return;
  for (const list of Object.values(snap.messages)) {
    const found = list.find((m) => m.id === messageId);
    if (found) {
      const target = isSuper ? found.super_reactions : found.reactions;
      const arr = target[emoji] ?? [];
      if (arr.includes(me)) {
        const next = arr.filter((u) => u !== me);
        if (next.length === 0) delete target[emoji];
        else target[emoji] = next;
      } else {
        target[emoji] = [...arr, me];
      }
      return;
    }
  }
}

export async function apiCreateSpace(
  name: string,
  description: string,
  vanitySlug?: string | null
): Promise<Space> {
  if (isTauri()) {
    return invoke<Space>("create_space_local", {
      name,
      description,
      vanitySlug: vanitySlug?.trim() || null,
    });
  }
  const store = getPreviewStore();
  const id = `sp-${Date.now()}`;
  const slug = vanitySlug?.trim().toLowerCase().replace(/\s+/g, "-") || null;
  const sp: Space = {
    id,
    name: name.trim(),
    description: description.trim(),
    icon_blob: null,
    banner_blob: null,
    splash_blob: null,
    vanity_slug: slug,
    owner_id: store.bootstrap.user_id,
    is_dm: false,
    is_group_dm: false,
    dm_peer_id: null,
    current_epoch: 1,
    created_at_ms: Date.now(),
    accent: avatarColor(name),
  };
  store.bootstrap.spaces.push(sp);
  store.snapshots[id] = {
    roles: [
      {
        id: `r-${id}-founders`,
        space_id: id,
        name: "Founders",
        color_rgb: 0x5865f2,
        hoisted: true,
        position: 100,
        permissions: PERMISSIONS.ADMINISTRATOR,
        mentionable: true,
      },
    ],
    channels: [
      { id: `c-${id}-g`, space_id: id, name: "general", topic: description, kind: "Text", position: 0, category_id: null, parent_channel_id: null, bitrate_kbps: 96 },
      { id: `c-${id}-v`, space_id: id, name: "Lounge", topic: "Voice", kind: "Voice", position: 1, category_id: null, parent_channel_id: null, bitrate_kbps: 384 },
    ],
    members: [
      { space_id: id, user_id: store.bootstrap.user_id, role: "Owner", nickname: null, space_avatar_blob: null, space_banner_blob: null, space_bio: null, space_avatar_decoration: null, space_profile_frame: null, custom_role_ids: [`r-${id}-founders`], x25519_public: null, endpoint_hint: null, joined_at_ms: Date.now() },
    ],
    messages: { [`c-${id}-g`]: [] },
    pinned_messages: { [`c-${id}-g`]: [] },
    polls: { [`c-${id}-g`]: [] },
    my_permissions: PERMISSIONS.ADMINISTRATOR,
  };
  return structuredClone(sp);
}

export async function apiUpdateSpace(
  spaceId: string,
  name: string,
  description: string,
  vanitySlug: string | null,
  iconBlob?: string | null,
  bannerBlob?: string | null,
  splashBlob?: string | null
): Promise<Space> {
  if (isTauri()) {
    return invoke<Space>("update_space", {
      spaceId,
      name,
      description,
      vanitySlug,
      iconBlob: iconBlob === undefined ? null : iconBlob,
      bannerBlob: bannerBlob === undefined ? null : bannerBlob,
      splashBlob: splashBlob === undefined ? null : splashBlob,
    });
  }
  const store = getPreviewStore();
  const sp = store.bootstrap.spaces.find((s) => s.id === spaceId);
  if (!sp) throw new Error("Space not found");
  sp.name = name.trim();
  sp.description = description.trim();
  sp.vanity_slug = vanitySlug?.trim().toLowerCase().replace(/\s+/g, "-") || null;
  if (iconBlob !== undefined) sp.icon_blob = iconBlob === "" ? null : iconBlob;
  if (bannerBlob !== undefined) sp.banner_blob = bannerBlob === "" ? null : bannerBlob;
  if (splashBlob !== undefined) sp.splash_blob = splashBlob === "" ? null : splashBlob;
  return structuredClone(sp);
}

export async function apiLeaveSpace(spaceId: string): Promise<void> {
  if (isTauri()) return invoke("leave_space", { spaceId });
  const store = getPreviewStore();
  store.bootstrap.spaces = store.bootstrap.spaces.filter((s) => s.id !== spaceId);
  delete store.snapshots[spaceId];
}

export async function apiGenerateInviteTicket(
  spaceId: string,
  vanitySlug?: string | null
): Promise<string> {
  if (isTauri()) {
    return invoke<string>("generate_invite_ticket", {
      spaceId,
      vanitySlug: vanitySlug ?? null,
    });
  }
  const store = getPreviewStore();
  const sp = store.bootstrap.spaces.find((s) => s.id === spaceId);
  if (!sp) throw new Error("Space not found");
  if (vanitySlug !== undefined) {
    sp.vanity_slug = vanitySlug?.trim().toLowerCase().replace(/\s+/g, "-") || null;
  }
  const payload = btoa(
    JSON.stringify({
      version: 1,
      space_id: sp.id,
      space_name: sp.name,
      vanity_slug: sp.vanity_slug,
    })
  ).replace(/=+$/g, "");
  return `chudcord://invite/${payload}`;
}

export async function apiJoinSpaceByTicket(rawTicket: string): Promise<Space> {
  if (isTauri()) return invoke<Space>("join_space_by_ticket", { rawTicket });
  if (!rawTicket.trim().startsWith("chudcord://invite/")) {
    throw new Error("Invite must start with chudcord://invite/");
  }
  const body = rawTicket.trim().slice("chudcord://invite/".length);
  let name = "Joined P2P Guild";
  let slug: string | null = null;
  try {
    const parsed = JSON.parse(atob(body));
    if (parsed.space_name) name = parsed.space_name;
    if (parsed.vanity_slug) slug = parsed.vanity_slug;
  } catch {
    if (body) name = body.slice(0, 24);
  }
  return apiCreateSpace(name, "Joined via P2P invite ticket", slug);
}

export async function apiCreateChannel(
  spaceId: string,
  name: string,
  kind: ChannelKind,
  categoryId: string | null,
  topic?: string,
  bitrateKbps?: number
): Promise<Channel> {
  if (isTauri()) {
    return invoke<Channel>("create_channel_local", {
      spaceId,
      name,
      kind: kind.toLowerCase(),
      topic: topic ?? "",
      categoryId,
      bitrateKbps: bitrateKbps ?? (kind === "Voice" ? 384 : 96),
    });
  }
  const store = getPreviewStore();
  const ch: Channel = {
    id: `c-${Date.now()}`,
    space_id: spaceId,
    name: name.trim(),
    topic: topic ?? "",
    kind,
    position: 99,
    category_id: categoryId,
    parent_channel_id: null,
    bitrate_kbps: bitrateKbps ?? (kind === "Voice" ? 384 : 96),
  };
  const snap = store.snapshots[spaceId];
  if (snap) {
    snap.channels.push(ch);
    snap.messages[ch.id] = [];
    snap.pinned_messages[ch.id] = [];
    if (!snap.polls) snap.polls = {};
    snap.polls[ch.id] = [];
  }
  return structuredClone(ch);
}

export async function apiUpdateChannel(
  spaceId: string,
  channelId: string,
  name: string,
  topic: string,
  categoryId: string | null,
  position: number,
  bitrateKbps: number
): Promise<Channel> {
  if (isTauri()) {
    return invoke<Channel>("update_channel", {
      spaceId,
      channelId,
      name,
      topic,
      categoryId,
      position,
      bitrateKbps,
    });
  }
  const store = getPreviewStore();
  const snap = store.snapshots[spaceId];
  const ch = snap?.channels.find((c) => c.id === channelId);
  if (!ch) throw new Error("Channel not found");
  ch.name = name.trim();
  ch.topic = topic.trim();
  ch.category_id = categoryId;
  ch.position = position;
  ch.bitrate_kbps = bitrateKbps;
  return structuredClone(ch);
}

export async function apiDeleteChannel(spaceId: string, channelId: string): Promise<void> {
  if (isTauri()) return invoke("delete_channel", { spaceId, channelId });
  const store = getPreviewStore();
  const snap = store.snapshots[spaceId];
  if (!snap) return;
  snap.channels = snap.channels.filter((c) => c.id !== channelId);
}

export async function apiCreateThread(
  spaceId: string,
  parentChannelId: string,
  starterMessageId: string | null,
  name: string
): Promise<Channel> {
  if (isTauri()) {
    return invoke<Channel>("create_thread", {
      spaceId,
      parentChannelId,
      starterMessageId,
      name,
    });
  }
  const store = getPreviewStore();
  const snap = store.snapshots[spaceId];
  const thread: Channel = {
    id: `th-${Date.now()}`,
    space_id: spaceId,
    name: name.trim(),
    topic: "",
    kind: "Thread",
    position: 0,
    category_id: null,
    parent_channel_id: parentChannelId,
    bitrate_kbps: 96,
  };
  if (snap) {
    snap.channels.push(thread);
    snap.messages[thread.id] = [];
    snap.pinned_messages[thread.id] = [];
    if (!snap.polls) snap.polls = {};
    snap.polls[thread.id] = [];
    if (starterMessageId) {
      const parentList = snap.messages[parentChannelId] ?? [];
      const starter = parentList.find((m) => m.id === starterMessageId);
      if (starter) starter.thread_id = thread.id;
    }
  }
  return structuredClone(thread);
}

export async function apiEditMessage(
  spaceId: string,
  messageId: string,
  newContent: string
): Promise<void> {
  if (isTauri()) return invoke("edit_message", { spaceId, messageId, newContent });
  const store = getPreviewStore();
  const snap = store.snapshots[spaceId];
  if (!snap) return;
  for (const list of Object.values(snap.messages)) {
    const found = list.find((m) => m.id === messageId);
    if (found) {
      found.content = newContent.trim();
      found.edited_at_ms = Date.now();
      return;
    }
  }
}

export async function apiDeleteMessage(spaceId: string, messageId: string): Promise<void> {
  if (isTauri()) return invoke("delete_message", { spaceId, messageId });
  const store = getPreviewStore();
  const snap = store.snapshots[spaceId];
  if (!snap) return;
  for (const [cid, list] of Object.entries(snap.messages)) {
    snap.messages[cid] = list.filter((m) => m.id !== messageId);
  }
  for (const [cid, list] of Object.entries(snap.pinned_messages)) {
    snap.pinned_messages[cid] = list.filter((m) => m.id !== messageId);
  }
}

export async function apiTogglePinMessage(
  spaceId: string,
  messageId: string,
  pinned: boolean
): Promise<void> {
  if (isTauri()) return invoke("toggle_pin_message", { spaceId, messageId, pinned });
  const store = getPreviewStore();
  const snap = store.snapshots[spaceId];
  if (!snap) return;
  for (const [cid, list] of Object.entries(snap.messages)) {
    const found = list.find((m) => m.id === messageId);
    if (found) {
      found.pinned = pinned;
      const pins = (snap.pinned_messages[cid] ?? []).filter((m) => m.id !== messageId);
      if (pinned) pins.unshift(structuredClone(found));
      snap.pinned_messages[cid] = pins;
      return;
    }
  }
}

export async function apiCreatePoll(
  spaceId: string,
  channelId: string,
  question: string,
  options: PollOption[],
  allowMultiselect: boolean,
  durationHours: number | null
): Promise<Poll> {
  if (isTauri()) {
    return invoke<Poll>("create_poll", {
      spaceId,
      channelId,
      question,
      options,
      allowMultiselect,
      durationHours,
    });
  }
  const store = getPreviewStore();
  const msg = await apiSendMessage(spaceId, channelId, `**Poll:** ${question.trim()}`, null);
  const poll: Poll = {
    id: `poll-${Date.now()}`,
    space_id: spaceId,
    channel_id: channelId,
    message_id: msg.id,
    question: question.trim(),
    options,
    allow_multiselect: allowMultiselect,
    expires_at_ms: durationHours ? Date.now() + durationHours * 3600000 : null,
    closed: false,
    created_at_ms: Date.now(),
    votes: {},
  };
  const snap = store.snapshots[spaceId];
  if (snap) {
    if (!snap.polls) snap.polls = {};
    snap.polls[channelId] = [...(snap.polls[channelId] ?? []), poll];
    const m = (snap.messages[channelId] ?? []).find((x) => x.id === msg.id);
    if (m) m.poll_id = poll.id;
  }
  return structuredClone(poll);
}

export async function apiVotePoll(
  spaceId: string,
  pollId: string,
  optionIndices: number[]
): Promise<void> {
  if (isTauri()) return invoke("vote_poll", { spaceId, pollId, optionIndices });
  const store = getPreviewStore();
  const me = store.bootstrap.user_id;
  const snap = store.snapshots[spaceId];
  if (!snap?.polls) return;
  for (const list of Object.values(snap.polls)) {
    const p = list.find((x) => x.id === pollId);
    if (p) {
      for (const k of Object.keys(p.votes)) {
        p.votes[k] = (p.votes[k] ?? []).filter((u) => u !== me);
        if (p.votes[k].length === 0) delete p.votes[k];
      }
      for (const idx of optionIndices) {
        const key = String(idx);
        p.votes[key] = [...(p.votes[key] ?? []), me];
      }
      return;
    }
  }
}

export async function apiSendTyping(spaceId: string, channelId: string): Promise<void> {
  if (isTauri()) return invoke("send_typing", { spaceId, channelId });
}

export async function apiUpsertGuildRole(
  spaceId: string,
  roleId: string | null,
  name: string,
  colorRgb: number,
  hoisted: boolean,
  position: number,
  permissionsMask: number,
  mentionable: boolean
): Promise<GuildRole> {
  if (isTauri()) {
    return invoke<GuildRole>("upsert_guild_role", {
      spaceId,
      roleId,
      name,
      colorRgb,
      hoisted,
      position,
      permissionsMask,
      mentionable,
    });
  }
  const store = getPreviewStore();
  const snap = store.snapshots[spaceId];
  const role: GuildRole = {
    id: roleId || `r-${Date.now()}`,
    space_id: spaceId,
    name: name.trim(),
    color_rgb: colorRgb & 0xffffff,
    hoisted,
    position,
    permissions: permissionsMask,
    mentionable,
  };
  if (snap) {
    const idx = snap.roles.findIndex((r) => r.id === role.id);
    if (idx >= 0) snap.roles[idx] = role;
    else snap.roles.push(role);
  }
  return structuredClone(role);
}

export async function apiDeleteGuildRole(spaceId: string, roleId: string): Promise<void> {
  if (isTauri()) return invoke("delete_guild_role", { spaceId, roleId });
  const store = getPreviewStore();
  const snap = store.snapshots[spaceId];
  if (!snap) return;
  snap.roles = snap.roles.filter((r) => r.id !== roleId);
  for (const m of snap.members) {
    m.custom_role_ids = m.custom_role_ids.filter((id) => id !== roleId);
  }
}

export async function apiSetMemberGuildRoles(
  spaceId: string,
  targetUserId: string,
  roleIds: string[]
): Promise<void> {
  if (isTauri()) {
    return invoke("set_member_guild_roles", { spaceId, targetUserId, roleIds });
  }
  const store = getPreviewStore();
  const snap = store.snapshots[spaceId];
  const member = snap?.members.find((m) => m.user_id === targetUserId);
  if (member) member.custom_role_ids = [...roleIds];
}

export async function apiKickMember(spaceId: string, targetUserId: string): Promise<void> {
  if (isTauri()) return invoke("kick_member", { spaceId, targetUserId });
  const store = getPreviewStore();
  const snap = store.snapshots[spaceId];
  if (!snap) return;
  snap.members = snap.members.filter((m) => m.user_id !== targetUserId);
}

export async function apiGenerateFriendTicket(): Promise<string> {
  if (isTauri()) return invoke<string>("generate_friend_ticket");
  const store = getPreviewStore();
  const payload = btoa(
    JSON.stringify({
      version: 1,
      user_id: store.bootstrap.user_id,
      display_name: store.bootstrap.profile.display_name,
    })
  ).replace(/=+$/g, "");
  return `chudcord://user/${payload}`;
}

export async function apiAddFriendByTicket(rawTicket: string): Promise<Space> {
  if (isTauri()) return invoke<Space>("add_friend_by_ticket", { rawTicket });
  if (!rawTicket.trim().startsWith("chudcord://user/")) {
    throw new Error("Friend ticket must start with chudcord://user/");
  }
  const store = getPreviewStore();
  const id = `dm-${Date.now()}`;
  const peerId = `peer-${Date.now()}`;
  store.bootstrap.profiles[peerId] = {
    ...store.bootstrap.profile,
    user_id: peerId,
    display_name: "New P2P Friend",
    handle: `peer_${String(Date.now()).slice(-4)}`,
    custom_status_text: "",
    presence: "Online",
  };
  const dm: Space = {
    id,
    name: "New P2P Friend",
    description: "End-to-end encrypted direct message",
    icon_blob: null,
    banner_blob: null,
    splash_blob: null,
    vanity_slug: null,
    owner_id: store.bootstrap.user_id,
    is_dm: true,
    is_group_dm: false,
    dm_peer_id: peerId,
    current_epoch: 1,
    created_at_ms: Date.now(),
  };
  store.bootstrap.spaces.push(dm);
  store.snapshots[id] = {
    roles: [],
    channels: [{ id: `ch-${id}`, space_id: id, name: dm.name, topic: dm.description, kind: "Text", position: 0, category_id: null, parent_channel_id: null, bitrate_kbps: 96 }],
    members: [
      { space_id: id, user_id: store.bootstrap.user_id, role: "Owner", nickname: null, space_avatar_blob: null, space_banner_blob: null, space_bio: null, space_avatar_decoration: null, space_profile_frame: null, custom_role_ids: [], x25519_public: null, endpoint_hint: null, joined_at_ms: Date.now() },
      { space_id: id, user_id: peerId, role: "Member", nickname: null, space_avatar_blob: null, space_banner_blob: null, space_bio: null, space_avatar_decoration: null, space_profile_frame: null, custom_role_ids: [], x25519_public: null, endpoint_hint: null, joined_at_ms: Date.now() },
    ],
    messages: { [`ch-${id}`]: [] },
    pinned_messages: { [`ch-${id}`]: [] },
    polls: { [`ch-${id}`]: [] },
    my_permissions: PERMISSIONS.DEFAULT_MEMBER_PERMISSIONS | PERMISSIONS.MANAGE_MESSAGES,
  };
  return structuredClone(dm);
}

export async function apiStartDmWithUser(targetUserId: string): Promise<Space> {
  if (isTauri()) return invoke<Space>("start_dm_with_user", { targetUserId });
  const store = getPreviewStore();
  const existing = store.bootstrap.spaces.find(
    (s) => s.is_dm && !s.is_group_dm && s.dm_peer_id === targetUserId
  );
  if (existing) return structuredClone(existing);
  const peer = store.bootstrap.profiles[targetUserId];
  const id = `dm-${targetUserId}`;
  const dm: Space = {
    id,
    name: peer?.display_name ?? "Direct Message",
    description: "End-to-end encrypted direct message",
    icon_blob: null,
    banner_blob: null,
    splash_blob: null,
    vanity_slug: null,
    owner_id: store.bootstrap.user_id,
    is_dm: true,
    is_group_dm: false,
    dm_peer_id: targetUserId,
    current_epoch: 1,
    created_at_ms: Date.now(),
  };
  store.bootstrap.spaces.push(dm);
  store.snapshots[id] = {
    roles: [],
    channels: [{ id: `ch-${id}`, space_id: id, name: dm.name, topic: dm.description, kind: "Text", position: 0, category_id: null, parent_channel_id: null, bitrate_kbps: 96 }],
    members: [
      { space_id: id, user_id: store.bootstrap.user_id, role: "Owner", nickname: null, space_avatar_blob: null, space_banner_blob: null, space_bio: null, space_avatar_decoration: null, space_profile_frame: null, custom_role_ids: [], x25519_public: null, endpoint_hint: null, joined_at_ms: Date.now() },
      { space_id: id, user_id: targetUserId, role: "Member", nickname: null, space_avatar_blob: null, space_banner_blob: null, space_bio: null, space_avatar_decoration: null, space_profile_frame: null, custom_role_ids: [], x25519_public: null, endpoint_hint: null, joined_at_ms: Date.now() },
    ],
    messages: { [`ch-${id}`]: [] },
    pinned_messages: { [`ch-${id}`]: [] },
    polls: { [`ch-${id}`]: [] },
    my_permissions: PERMISSIONS.DEFAULT_MEMBER_PERMISSIONS | PERMISSIONS.MANAGE_MESSAGES,
  };
  return structuredClone(dm);
}

export async function apiCreateGroupDm(name: string, memberUserIds: string[]): Promise<Space> {
  if (isTauri()) return invoke<Space>("create_group_dm", { name, memberUserIds });
  const store = getPreviewStore();
  const id = `gdm-${Date.now()}`;
  const sp: Space = {
    id,
    name: name.trim() || "Group DM",
    description: "Encrypted Group DM",
    icon_blob: null,
    banner_blob: null,
    splash_blob: null,
    vanity_slug: null,
    owner_id: store.bootstrap.user_id,
    is_dm: true,
    is_group_dm: true,
    dm_peer_id: null,
    current_epoch: 1,
    created_at_ms: Date.now(),
    member_count: memberUserIds.length + 1,
  };
  store.bootstrap.spaces.push(sp);
  store.snapshots[id] = {
    roles: [],
    channels: [
      { id: `ch-${id}-txt`, space_id: id, name: "group-dm", topic: "End-to-end encrypted group conversation", kind: "Text", position: 0, category_id: null, parent_channel_id: null, bitrate_kbps: 96 },
      { id: `ch-${id}-vc`, space_id: id, name: "Group Call", topic: "384 kbps Opus voice", kind: "Voice", position: 1, category_id: null, parent_channel_id: null, bitrate_kbps: 384 },
    ],
    members: [
      store.bootstrap.user_id,
      ...memberUserIds,
    ].map((uid, idx) => ({
      space_id: id,
      user_id: uid,
      role: idx === 0 ? "Owner" : "Member",
      nickname: null,
      space_avatar_blob: null,
      space_banner_blob: null,
      space_bio: null,
      space_avatar_decoration: null,
      space_profile_frame: null,
      custom_role_ids: [],
      x25519_public: null,
      endpoint_hint: null,
      joined_at_ms: Date.now(),
    })),
    messages: { [`ch-${id}-txt`]: [] },
    pinned_messages: { [`ch-${id}-txt`]: [] },
    polls: { [`ch-${id}-txt`]: [] },
    my_permissions: PERMISSIONS.DEFAULT_MEMBER_PERMISSIONS | PERMISSIONS.MANAGE_MESSAGES,
  };
  return structuredClone(sp);
}

export async function apiUpdateProfile(profile: UserProfile): Promise<UserProfile> {
  if (isTauri()) return invoke<UserProfile>("update_profile_local", { profile });
  const store = getPreviewStore();
  store.bootstrap.profile = structuredClone(profile);
  store.bootstrap.profiles[profile.user_id] = structuredClone(profile);
  return structuredClone(profile);
}

export async function apiUpdateSpaceMemberProfile(
  spaceId: string,
  memberProfile: SpaceMemberProfile
): Promise<void> {
  if (isTauri()) {
    return invoke("update_space_member_profile", { spaceId, memberProfile });
  }
  const store = getPreviewStore();
  const snap = store.snapshots[spaceId];
  const me = snap?.members.find((m) => m.user_id === store.bootstrap.user_id);
  if (me) {
    me.nickname = memberProfile.nickname;
    me.space_avatar_blob = memberProfile.avatar_blob;
    me.space_banner_blob = memberProfile.banner_blob;
    me.space_bio = memberProfile.bio;
    me.space_avatar_decoration = memberProfile.avatar_decoration;
    me.space_profile_frame = memberProfile.profile_frame;
  }
}

export async function apiUpdateConfig(config: AppConfig): Promise<AppConfig> {
  if (isTauri()) return invoke<AppConfig>("update_config_local", { config });
  const store = getPreviewStore();
  store.bootstrap.config = structuredClone(config);
  return structuredClone(config);
}

export async function apiSyncNow(): Promise<void> {
  if (isTauri()) return invoke("sync_now");
}

// =============================================================================
// Phase 4: Zero-RAM File Ingestion, Resumable Chunked Downloads & Expressions
// =============================================================================

export async function apiPickFiles(
  multiple: boolean,
  filterKind?: "image" | "audio" | "all"
): Promise<StagedAttachment[]> {
  if (isTauri()) {
    return invoke<StagedAttachment[]>("pick_files_for_upload", {
      multiple,
      filterKind: filterKind === "image" || filterKind === "audio" ? filterKind : null,
    });
  }
  // Browser preview fallback using a transient file input (never persists to localStorage).
  return new Promise((resolve) => {
    const input = document.createElement("input");
    input.type = "file";
    input.multiple = multiple;
    if (filterKind === "image") input.accept = "image/png,image/gif,image/webp,image/jpeg,image/apng";
    else if (filterKind === "audio") input.accept = "audio/ogg,audio/mpeg,audio/wav,audio/flac";
    input.onchange = async () => {
      const files = Array.from(input.files ?? []);
      const out: StagedAttachment[] = [];
      for (const f of files) {
        const dataUrl = await new Promise<string>((res) => {
          const reader = new FileReader();
          reader.onload = () => res(String(reader.result || ""));
          reader.onerror = () => res("");
          reader.readAsDataURL(f);
        });
        out.push({
          hash: dataUrl || `preview-${Date.now()}-${f.name}`,
          filename: f.name,
          mime: f.type || "application/octet-stream",
          size_bytes: f.size,
          animated: f.type === "image/gif",
          previewDataUrl: f.type.startsWith("image/") ? dataUrl : undefined,
        });
      }
      resolve(out);
    };
    input.oncancel = () => resolve([]);
    input.click();
  });
}

export async function apiIngestFilePaths(paths: string[]): Promise<StagedAttachment[]> {
  if (isTauri()) return invoke<StagedAttachment[]>("ingest_file_paths", { paths });
  return [];
}

export async function apiSaveRemixImage(
  base64Data: string,
  filename: string
): Promise<StagedAttachment> {
  if (isTauri()) {
    return invoke<StagedAttachment>("save_remix_image", { base64Data, filename });
  }
  const approxSize = Math.round((base64Data.length * 3) / 4);
  return {
    hash: base64Data,
    filename: filename || "remix.png",
    mime: base64Data.startsWith("data:image/webp") ? "image/webp" : "image/png",
    size_bytes: approxSize,
    animated: false,
    previewDataUrl: base64Data,
  };
}

export async function apiSaveBlobAs(
  hash: string,
  suggestedFilename: string
): Promise<string | null> {
  if (isTauri()) {
    return invoke<string | null>("save_blob_as", { hash, suggestedFilename });
  }
  if (hash.startsWith("data:") || hash.startsWith("http")) {
    const a = document.createElement("a");
    a.href = hash;
    a.download = suggestedFilename;
    a.click();
    return suggestedFilename;
  }
  return null;
}

export async function apiOpenBlobInSystem(hash: string, filename: string): Promise<void> {
  if (isTauri()) return invoke("open_blob_in_system", { hash, filename });
}

export async function apiCheckBlobsLocal(hashes: string[]): Promise<Record<string, boolean>> {
  if (isTauri()) return invoke<Record<string, boolean>>("check_blobs_local", { hashes });
  const map: Record<string, boolean> = {};
  for (const h of hashes) {
    map[h] = h.startsWith("data:") || h.startsWith("http");
  }
  return map;
}

export async function apiStartBlobDownload(
  spaceId: string,
  hash: string,
  filename: string,
  expectedSize?: number | null
): Promise<void> {
  if (isTauri()) {
    return invoke("start_blob_download", {
      spaceId,
      hash,
      filename,
      expectedSize: expectedSize ?? null,
    });
  }
}

export async function apiPauseBlobDownload(hash: string): Promise<void> {
  if (isTauri()) return invoke("pause_blob_download", { hash });
}

export async function apiCancelBlobDownload(hash: string): Promise<void> {
  if (isTauri()) return invoke("cancel_blob_download", { hash });
}

export async function apiUpsertCustomEmoji(
  spaceId: string,
  emojiId: string | null,
  name: string,
  blobHash: string,
  mime: string,
  animated: boolean
): Promise<CustomEmoji> {
  if (isTauri()) {
    return invoke<CustomEmoji>("upsert_custom_emoji", {
      spaceId,
      emojiId,
      name,
      blobHash,
      mime,
      animated,
    });
  }
  const store = getPreviewStore();
  const list = (store.bootstrap.custom_emojis ??= []);
  const cleanName = name.trim().replace(/^:+|:+$/g, "").toLowerCase().replace(/[^a-z0-9_]/g, "_");
  const existingIdx = emojiId ? list.findIndex((e) => e.id === emojiId) : -1;
  const item: CustomEmoji = {
    id: emojiId || `ce-${Date.now()}`,
    space_id: spaceId,
    name: cleanName || "emoji",
    blob_hash: blobHash,
    mime,
    animated,
    created_by: store.bootstrap.user_id,
    created_at_ms: Date.now(),
  };
  if (existingIdx >= 0) list[existingIdx] = item;
  else list.push(item);
  return structuredClone(item);
}

export async function apiDeleteCustomEmoji(spaceId: string, emojiId: string): Promise<void> {
  if (isTauri()) return invoke("delete_custom_emoji", { spaceId, emojiId });
  const store = getPreviewStore();
  store.bootstrap.custom_emojis = (store.bootstrap.custom_emojis ?? []).filter(
    (e) => e.id !== emojiId
  );
}

export async function apiUpsertCustomSticker(
  spaceId: string,
  stickerId: string | null,
  name: string,
  description: string,
  tags: string,
  blobHash: string,
  mime: string,
  animated: boolean
): Promise<CustomSticker> {
  if (isTauri()) {
    return invoke<CustomSticker>("upsert_custom_sticker", {
      spaceId,
      stickerId,
      name,
      description,
      tags,
      blobHash,
      mime,
      animated,
    });
  }
  const store = getPreviewStore();
  const list = (store.bootstrap.custom_stickers ??= []);
  const existingIdx = stickerId ? list.findIndex((s) => s.id === stickerId) : -1;
  const item: CustomSticker = {
    id: stickerId || `cs-${Date.now()}`,
    space_id: spaceId,
    name: name.trim(),
    description: description.trim(),
    tags: tags.trim(),
    blob_hash: blobHash,
    mime,
    animated,
    created_by: store.bootstrap.user_id,
    created_at_ms: Date.now(),
  };
  if (existingIdx >= 0) list[existingIdx] = item;
  else list.push(item);
  return structuredClone(item);
}

export async function apiDeleteCustomSticker(spaceId: string, stickerId: string): Promise<void> {
  if (isTauri()) return invoke("delete_custom_sticker", { spaceId, stickerId });
  const store = getPreviewStore();
  store.bootstrap.custom_stickers = (store.bootstrap.custom_stickers ?? []).filter(
    (s) => s.id !== stickerId
  );
}

// =============================================================================
// Phase 5: Voice (384 kbps Opus), 4K60 Screen Share, Webcam, Clips & Soundboard
// =============================================================================

export async function apiListAudioDevices(): Promise<AudioDevicesList> {
  if (isTauri()) return invoke<AudioDevicesList>("list_audio_devices");
  return {
    inputs: [
      { id: "default-in", name: "Default Microphone (WASAPI)", is_default: true },
      { id: "in-1", name: "HyperX QuadCast S", is_default: false },
    ],
    outputs: [
      { id: "default-out", name: "Default Headphones (WASAPI)", is_default: true },
      { id: "out-1", name: "Focusrite Scarlett 2i2", is_default: false },
    ],
  };
}

export async function apiJoinVoiceChannel(spaceId: string, channelId: string): Promise<VoiceStatePayload> {
  if (isTauri()) return invoke<VoiceStatePayload>("join_voice_channel", { spaceId, channelId });
  const store = getPreviewStore();
  const me = store.bootstrap.user_id;
  return {
    session: {
      space_id: spaceId,
      channel_id: channelId,
      muted: false,
      deafened: false,
      sharing_screen: false,
      camera_on: false,
      stream_title: null,
      watching_broadcaster: "ed25519-fynn",
    },
    participants: [
      { space_id: spaceId, channel_id: channelId, user_id: me, muted: false, deafened: false, sharing_screen: false, camera_on: false, stream_title: null },
      { space_id: spaceId, channel_id: channelId, user_id: "ed25519-fynn", muted: false, deafened: false, sharing_screen: true, camera_on: false, stream_title: "Rust 4K60 Benchmark" },
      { space_id: spaceId, channel_id: channelId, user_id: "ed25519-kotti", muted: false, deafened: false, sharing_screen: false, camera_on: true, stream_title: null },
      { space_id: spaceId, channel_id: channelId, user_id: "ed25519-snazzy", muted: true, deafened: false, sharing_screen: false, camera_on: false, stream_title: null },
    ],
    speaking_user_ids: [me, "ed25519-fynn"],
    relay_viewer_count: 3,
    is_relay_tree_active: false,
    device_warning: null,
  };
}

export async function apiLeaveVoiceChannel(): Promise<VoiceStatePayload> {
  if (isTauri()) return invoke<VoiceStatePayload>("leave_voice_channel");
  return {
    session: null,
    participants: [],
    speaking_user_ids: [],
    relay_viewer_count: 0,
    is_relay_tree_active: false,
    device_warning: null,
  };
}

export async function apiSetVoiceMute(muted: boolean): Promise<VoiceStatePayload> {
  if (isTauri()) return invoke<VoiceStatePayload>("set_voice_mute", { muted });
  return { session: null, participants: [], speaking_user_ids: [], relay_viewer_count: 0, is_relay_tree_active: false, device_warning: null };
}

export async function apiSetVoiceDeafen(deafened: boolean): Promise<VoiceStatePayload> {
  if (isTauri()) return invoke<VoiceStatePayload>("set_voice_deafen", { deafened });
  return { session: null, participants: [], speaking_user_ids: [], relay_viewer_count: 0, is_relay_tree_active: false, device_warning: null };
}

export async function apiSetPttPressed(pressed: boolean): Promise<void> {
  if (isTauri()) return invoke("set_ptt_pressed", { pressed });
}

export async function apiSetRnnoise(enabled: boolean): Promise<void> {
  if (isTauri()) return invoke("set_rnnoise", { enabled });
}

export async function apiSetPeerVolume(userId: string, gain: number): Promise<void> {
  if (isTauri()) return invoke("set_peer_volume", { userId, gain });
}

export async function apiSetPeerMuted(userId: string, muted: boolean): Promise<void> {
  if (isTauri()) return invoke("set_peer_muted", { userId, muted });
}

export async function apiSetMicTest(enabled: boolean): Promise<void> {
  if (isTauri()) return invoke("set_mic_test", { enabled });
}

export async function apiGetVoiceState(): Promise<VoiceStatePayload> {
  if (isTauri()) return invoke<VoiceStatePayload>("get_voice_state");
  return { session: null, participants: [], speaking_user_ids: [], relay_viewer_count: 0, is_relay_tree_active: false, device_warning: null };
}

export async function apiListCaptureSources(): Promise<CaptureSourceInfo[]> {
  if (isTauri()) return invoke<CaptureSourceInfo[]>("list_capture_sources");
  const svgThumb = (bg1: string, bg2: string, title: string, sub: string) =>
    "data:image/svg+xml;utf8," +
    encodeURIComponent(
      `<svg xmlns="http://www.w3.org/2000/svg" width="320" height="180" viewBox="0 0 320 180"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="${bg1}"/><stop offset="100%" stop-color="${bg2}"/></linearGradient></defs><rect width="320" height="180" fill="url(#g)"/><rect x="16" y="16" width="288" height="148" rx="8" fill="rgba(0,0,0,0.34)" stroke="rgba(255,255,255,0.22)"/><text x="160" y="88" text-anchor="middle" fill="#fff" font-family="Inter,sans-serif" font-size="16" font-weight="700">${title}</text><text x="160" y="112" text-anchor="middle" fill="rgba(255,255,255,0.8)" font-family="monospace" font-size="12">${sub}</text></svg>`
    );
  return [
    { id: "monitor:0", title: "Display 1 (Primary)", app_name: "3840×2160", is_monitor: true, width: 3840, height: 2160, thumb_url: svgThumb("#3b82f6", "#6366f1", "Primary Display", "3840×2160 · DXGI") },
    { id: "monitor:1", title: "Display 2", app_name: "2560×1440", is_monitor: true, width: 2560, height: 1440, thumb_url: svgThumb("#0f172a", "#334155", "Secondary Display", "2560×1440 · DXGI") },
    { id: "window:101", title: "VS Code — chudcord-media", app_name: "Code.exe", is_monitor: false, width: 1920, height: 1080, thumb_url: svgThumb("#1e1b4b", "#5865f2", "VS Code", "1920×1080") },
    { id: "window:102", title: "HELLDIVERS™ 2", app_name: "helldivers2.exe", is_monitor: false, width: 2560, height: 1440, thumb_url: svgThumb("#7c2d12", "#f59e0b", "HELLDIVERS 2", "2560×1440") },
  ];
}

export async function apiStartScreenShare(
  sourceId: string,
  width: number,
  height: number,
  fps: number,
  captureSystemAudio: boolean,
  streamTitle?: string | null
): Promise<VoiceStatePayload> {
  if (isTauri()) {
    return invoke<VoiceStatePayload>("start_screen_share", {
      sourceId,
      width,
      height,
      fps,
      captureSystemAudio,
      streamTitle: streamTitle ?? null,
    });
  }
  return { session: null, participants: [], speaking_user_ids: [], relay_viewer_count: 0, is_relay_tree_active: false, device_warning: null };
}

export async function apiStopScreenShare(): Promise<VoiceStatePayload> {
  if (isTauri()) return invoke<VoiceStatePayload>("stop_screen_share");
  return { session: null, participants: [], speaking_user_ids: [], relay_viewer_count: 0, is_relay_tree_active: false, device_warning: null };
}

export async function apiWatchStream(
  spaceId: string,
  channelId: string,
  broadcasterUserId: string,
  watch: boolean
): Promise<VoiceStatePayload> {
  if (isTauri()) {
    return invoke<VoiceStatePayload>("watch_stream", {
      spaceId,
      channelId,
      broadcasterUserId,
      watch,
    });
  }
  return { session: null, participants: [], speaking_user_ids: [], relay_viewer_count: 0, is_relay_tree_active: false, device_warning: null };
}

export async function apiListCameras(): Promise<CameraDeviceInfo[]> {
  if (isTauri()) return invoke<CameraDeviceInfo[]>("list_cameras");
  return [
    { index: 0, name: "Logitech Brio 4K Stream Edition", description: "MSMF Native Camera" },
    { index: 1, name: "Virtual Studio Camera", description: "DirectShow / MSMF" },
  ];
}

export async function apiStartCamera(cameraIndex: number, previewOnly: boolean): Promise<VoiceStatePayload> {
  if (isTauri()) return invoke<VoiceStatePayload>("start_camera", { cameraIndex, previewOnly });
  return { session: null, participants: [], speaking_user_ids: [], relay_viewer_count: 0, is_relay_tree_active: false, device_warning: null };
}

export async function apiStopCamera(): Promise<VoiceStatePayload> {
  if (isTauri()) return invoke<VoiceStatePayload>("stop_camera");
  return { session: null, participants: [], speaking_user_ids: [], relay_viewer_count: 0, is_relay_tree_active: false, device_warning: null };
}

export async function apiSetVideoBackground(mode: string, customBlobHash?: string | null): Promise<AppConfig> {
  if (isTauri()) {
    return invoke<AppConfig>("set_video_background", {
      mode,
      customBlobHash: customBlobHash ?? null,
    });
  }
  const store = getPreviewStore();
  store.bootstrap.config.video.video_background = mode;
  if (customBlobHash !== undefined) {
    store.bootstrap.config.video.custom_background_blob = customBlobHash || null;
  }
  return structuredClone(store.bootstrap.config);
}

export async function apiSubscribeVideoStream(
  streamKey: string,
  onBinaryFrame: (buf: ArrayBuffer) => void
): Promise<void> {
  if (!isTauri()) return;
  const ch = new TauriChannel<ArrayBuffer>();
  ch.onmessage = (msg) => {
    if (msg instanceof ArrayBuffer) {
      onBinaryFrame(msg);
    } else if (ArrayBuffer.isView(msg)) {
      const view = msg as ArrayBufferView;
      const copy = new Uint8Array(view.byteLength);
      copy.set(new Uint8Array(view.buffer, view.byteOffset, view.byteLength));
      onBinaryFrame(copy.buffer);
    }
  };
  await invoke("subscribe_video_stream", { streamKey, onFrame: ch });
}

export async function apiUpsertSoundboardClip(
  spaceId: string,
  clipId: string | null,
  name: string,
  emoji: string,
  blobHash: string,
  mime: string,
  durationMs: number,
  volumePct: number
): Promise<SoundboardClip> {
  if (isTauri()) {
    return invoke<SoundboardClip>("upsert_soundboard_clip", {
      spaceId,
      clipId,
      name,
      emoji,
      blobHash,
      mime,
      durationMs,
      volumePct,
    });
  }
  const store = getPreviewStore();
  const list = (store.bootstrap.soundboard_clips ??= []);
  const item: SoundboardClip = {
    id: clipId || `sb-${Date.now()}`,
    space_id: spaceId,
    name: name.trim(),
    emoji: emoji.trim() || "🔊",
    blob_hash: blobHash,
    mime,
    duration_ms: durationMs,
    volume_pct: volumePct,
    created_by: store.bootstrap.user_id,
    created_at_ms: Date.now(),
  };
  const idx = clipId ? list.findIndex((c) => c.id === clipId) : -1;
  if (idx >= 0) list[idx] = item;
  else list.push(item);
  return structuredClone(item);
}

export async function apiDeleteSoundboardClip(spaceId: string, clipId: string): Promise<void> {
  if (isTauri()) return invoke("delete_soundboard_clip", { spaceId, clipId });
  const store = getPreviewStore();
  store.bootstrap.soundboard_clips = (store.bootstrap.soundboard_clips ?? []).filter((c) => c.id !== clipId);
}

export async function apiPlaySoundboardClip(
  clipIdOrPreset: string,
  isEntrance: boolean,
  previewOnly: boolean
): Promise<SoundboardPlayedEvent | null> {
  if (isTauri()) {
    return invoke<SoundboardPlayedEvent | null>("play_soundboard_clip", {
      clipIdOrPreset,
      isEntrance,
      previewOnly,
    });
  }
  // Short gentle WebAudio synth chime in browser preview mode (!isTauri())
  try {
    const AudioCtx = window.AudioContext || (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
    if (AudioCtx) {
      const ctx = new AudioCtx();
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.type = "triangle";
      osc.frequency.setValueAtTime(clipIdOrPreset.includes("fanfare") ? 587 : 523, ctx.currentTime);
      osc.frequency.exponentialRampToValueAtTime(clipIdOrPreset.includes("boom") ? 110 : 784, ctx.currentTime + 0.16);
      gain.gain.setValueAtTime(0.08, ctx.currentTime);
      gain.gain.exponentialRampToValueAtTime(0.001, ctx.currentTime + 0.22);
      osc.connect(gain);
      gain.connect(ctx.destination);
      osc.start();
      osc.stop(ctx.currentTime + 0.24);
    }
  } catch {
    // ignore autoplay restriction
  }
  const store = getPreviewStore();
  const clip = (store.bootstrap.soundboard_clips ?? []).find((c) => c.id === clipIdOrPreset);
  if (previewOnly) return null;
  return {
    space_id: "sp-hq",
    channel_id: "c-lounge",
    user_id: store.bootstrap.user_id,
    clip_id: clipIdOrPreset,
    clip_name: clip?.name ?? clipIdOrPreset,
    emoji: clip?.emoji ?? "🔔",
    is_entrance: isEntrance,
  };
}

export async function apiSaveClip(
  trimStartMs?: number | null,
  trimEndMs?: number | null
): Promise<SavedClipInfo> {
  if (isTauri()) {
    return invoke<SavedClipInfo>("save_clip", {
      trimStartMs: trimStartMs ?? null,
      trimEndMs: trimEndMs ?? null,
    });
  }
  return {
    hash: `preview-clip-${Date.now()}`,
    filename: `chudcord-clip-${new Date().toISOString().slice(11, 19).replace(/:/g, "")}.avi`,
    mime: "video/x-msvideo",
    size_bytes: 18_420_000,
    duration_ms: Math.max(2000, (trimEndMs ?? 15000) - (trimStartMs ?? 0)),
    width: 1280,
    height: 720,
    frame_count: 225,
    has_audio: true,
  };
}

export interface BackendEventHandlers {
  onNodeOnline?: (payload: { endpoint_id: string; relay_url: string | null }) => void;
  onSpaceSynced?: (payload: SpaceSyncedPayload) => void;
  onDmReceived?: (payload: SpaceSyncedPayload) => void;
  onTyping?: (payload: TypingEventPayload) => void;
  onPresence?: (payload: PresenceEventPayload) => void;
  onPeerError?: (payload: { context: string; error: string }) => void;
  onBlobFetched?: (payload: { hash: string }) => void;
  onBlobProgress?: (payload: BlobProgressEvent) => void;
  onFilesDropped?: (paths: string[]) => void;
  onFilesDragHover?: (hovering: boolean) => void;
  onVoiceState?: (payload: VoiceStatePayload) => void;
  onSpeaking?: (payload: { speaking_user_ids: string[] }) => void;
  onAudioLevel?: (payload: AudioLevelEvent) => void;
  onSoundboardPlayed?: (payload: SoundboardPlayedEvent) => void;
}

export function subscribeToBackendEvents(handlers: BackendEventHandlers): () => void {
  if (!isTauri()) return () => {};
  const listeners: Promise<UnlistenFn>[] = [];
  if (handlers.onNodeOnline) {
    listeners.push(listen("chudcord://node-online", (e) => handlers.onNodeOnline?.(e.payload as { endpoint_id: string; relay_url: string | null })));
  }
  if (handlers.onSpaceSynced) {
    listeners.push(listen("chudcord://space-synced", (e) => handlers.onSpaceSynced?.(e.payload as SpaceSyncedPayload)));
  }
  if (handlers.onDmReceived) {
    listeners.push(listen("chudcord://dm-received", (e) => handlers.onDmReceived?.(e.payload as SpaceSyncedPayload)));
  }
  if (handlers.onTyping) {
    listeners.push(listen("chudcord://typing", (e) => handlers.onTyping?.(e.payload as TypingEventPayload)));
  }
  if (handlers.onPresence) {
    listeners.push(listen("chudcord://presence", (e) => handlers.onPresence?.(e.payload as PresenceEventPayload)));
  }
  if (handlers.onPeerError) {
    listeners.push(listen("chudcord://peer-error", (e) => handlers.onPeerError?.(e.payload as { context: string; error: string })));
  }
  if (handlers.onBlobFetched) {
    listeners.push(listen("chudcord://blob-fetched", (e) => handlers.onBlobFetched?.(e.payload as { hash: string })));
  }
  if (handlers.onBlobProgress) {
    listeners.push(listen("chudcord://blob-progress", (e) => handlers.onBlobProgress?.(e.payload as BlobProgressEvent)));
  }
  if (handlers.onFilesDropped) {
    listeners.push(listen("chudcord://files-dropped", (e) => handlers.onFilesDropped?.(e.payload as string[])));
  }
  if (handlers.onFilesDragHover) {
    listeners.push(listen("chudcord://files-drag-hover", (e) => handlers.onFilesDragHover?.(e.payload as boolean)));
  }
  if (handlers.onVoiceState) {
    listeners.push(listen("chudcord://voice-state", (e) => handlers.onVoiceState?.(e.payload as VoiceStatePayload)));
  }
  if (handlers.onSpeaking) {
    listeners.push(listen("chudcord://speaking", (e) => handlers.onSpeaking?.(e.payload as { speaking_user_ids: string[] })));
  }
  if (handlers.onAudioLevel) {
    listeners.push(listen("chudcord://audio-level", (e) => handlers.onAudioLevel?.(e.payload as AudioLevelEvent)));
  }
  if (handlers.onSoundboardPlayed) {
    listeners.push(listen("chudcord://soundboard-played", (e) => handlers.onSoundboardPlayed?.(e.payload as SoundboardPlayedEvent)));
  }
  return () => {
    for (const p of listeners) {
      void p.then((unlisten) => unlisten());
    }
  };
}
