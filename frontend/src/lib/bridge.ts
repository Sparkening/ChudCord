import { invoke } from "@tauri-apps/api/core";
import type {
  AppConfig,
  BootstrapState,
  Channel,
  ChannelKind,
  ChatMessage,
  Space,
  SpaceSnapshot,
  UserProfile,
} from "./types";

export function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export function blobUrl(hash: string | null | undefined): string | null {
  if (!hash) return null;
  if (hash.startsWith("http") || hash.startsWith("data:")) return hash;
  return `chudblob://localhost/${hash}`;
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
            content: "The hover toolbar, role-colored member list, and thought-bubble profile popout look ridiculously crisp at `1440×900`.",
            reply_to: null,
            attachments: [],
            reactions: { "✅": [me] },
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
    },
  };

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
      vad_threshold_db: -42,
      push_to_talk: false,
      rnnoise_enabled: true,
      opus_bitrate_kbps: 384,
      entrance_sound: "chime",
    },
    video: {
      preferred_height: 2160,
      preferred_fps: 60,
      hardware_encoding: true,
      capture_system_audio: true,
      video_background: "blur",
      clips_enabled: true,
      clip_buffer_secs: 60,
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
  replyTo: string | null
): Promise<ChatMessage> {
  if (isTauri()) {
    return invoke<ChatMessage>("send_message_local", {
      spaceId,
      channelId,
      content,
      replyTo,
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
    attachments: [],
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

export async function apiCreateSpace(name: string, description: string): Promise<Space> {
  if (isTauri()) return invoke<Space>("create_space_local", { name, description });
  const store = getPreviewStore();
  const id = `sp-${Date.now()}`;
  const sp: Space = {
    id,
    name: name.trim(),
    description: description.trim(),
    icon_blob: null,
    banner_blob: null,
    vanity_slug: null,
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
    roles: [],
    channels: [
      { id: `c-${id}-g`, space_id: id, name: "general", topic: description, kind: "Text", position: 0, category_id: "cat-text", parent_channel_id: null, bitrate_kbps: 96 },
      { id: `c-${id}-v`, space_id: id, name: "Lounge", topic: "Voice", kind: "Voice", position: 0, category_id: "cat-voice", parent_channel_id: null, bitrate_kbps: 384 },
    ],
    members: [
      { space_id: id, user_id: store.bootstrap.user_id, role: "Owner", nickname: null, space_avatar_blob: null, space_banner_blob: null, space_bio: null, space_avatar_decoration: null, space_profile_frame: null, custom_role_ids: [], x25519_public: null, endpoint_hint: null, joined_at_ms: Date.now() },
    ],
    messages: { [`c-${id}-g`]: [] },
    pinned_messages: { [`c-${id}-g`]: [] },
  };
  return structuredClone(sp);
}

export async function apiCreateChannel(
  spaceId: string,
  name: string,
  kind: ChannelKind,
  categoryId: string | null
): Promise<Channel> {
  if (isTauri()) {
    return invoke<Channel>("create_channel_local", {
      spaceId,
      name,
      kind: kind.toLowerCase(),
      categoryId,
    });
  }
  const store = getPreviewStore();
  const ch: Channel = {
    id: `c-${Date.now()}`,
    space_id: spaceId,
    name: name.trim(),
    topic: "",
    kind,
    position: 99,
    category_id: categoryId,
    parent_channel_id: null,
    bitrate_kbps: kind === "Voice" ? 384 : 96,
  };
  const snap = store.snapshots[spaceId];
  if (snap) {
    snap.channels.push(ch);
    snap.messages[ch.id] = [];
  }
  return structuredClone(ch);
}

export async function apiUpdateProfile(profile: UserProfile): Promise<UserProfile> {
  if (isTauri()) return invoke<UserProfile>("update_profile_local", { profile });
  const store = getPreviewStore();
  store.bootstrap.profile = structuredClone(profile);
  store.bootstrap.profiles[profile.user_id] = structuredClone(profile);
  return structuredClone(profile);
}

export async function apiUpdateConfig(config: AppConfig): Promise<AppConfig> {
  if (isTauri()) return invoke<AppConfig>("update_config_local", { config });
  const store = getPreviewStore();
  store.bootstrap.config = structuredClone(config);
  return structuredClone(config);
}
