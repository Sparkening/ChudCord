export type BaseThemeId = "light" | "ash" | "dark" | "onyx";

export type ColorThemeId =
  | "blurple-twilight"
  | "sunset"
  | "crimson-velvet"
  | "mint-apple"
  | "chroma-glow"
  | "forest"
  | "midnight"
  | "cyberpunk"
  | "desert-rose"
  | "citrus-sherbert"
  | "hanami"
  | "retro-rain";

export type ThemeId = BaseThemeId | ColorThemeId;

export const BASE_THEME_IDS: readonly BaseThemeId[] = ["light", "ash", "dark", "onyx"];

export function isBaseTheme(id: ThemeId): id is BaseThemeId {
  return (BASE_THEME_IDS as readonly string[]).includes(id);
}

export type ChannelKind =
  | "Text"
  | "Voice"
  | "Category"
  | "Stage"
  | "Forum"
  | "Thread";

export type PresenceStatus =
  | "Online"
  | "Idle"
  | "DoNotDisturb"
  | "Invisible"
  | "Offline";

export interface UserProfile {
  user_id: string;
  display_name: string;
  handle: string;
  avatar_blob: string | null;
  avatar_mime: string | null;
  banner_blob: string | null;
  banner_color: string;
  bio: string;
  pronouns: string;
  accent_primary: string;
  accent_secondary: string;
  presence: PresenceStatus;
  custom_status_text: string;
  custom_status_emoji: string;
  avatar_decoration: string | null;
  profile_effect: string | null;
  display_name_style: string | null;
  profile_frame: string | null;
  typing_style: string | null;
  custom_typing_text: string | null;
  updated_at_ms: number;
  guild_tag?: string;
  activity?: string;
}

export interface Space {
  id: string;
  name: string;
  description: string;
  icon_blob: string | null;
  banner_blob: string | null;
  splash_blob: string | null;
  vanity_slug: string | null;
  owner_id: string;
  is_dm: boolean;
  is_group_dm: boolean;
  dm_peer_id: string | null;
  current_epoch: number;
  created_at_ms: number;
  accent?: string;
  unread?: number;
  member_count?: number;
}

export interface ServerFolder {
  id: string;
  name: string;
  color_rgb: number;
  position: number;
  space_ids: string[];
}

export interface GuildRole {
  id: string;
  space_id: string;
  name: string;
  color_rgb: number;
  hoisted: boolean;
  position: number;
  permissions: number;
  mentionable: boolean;
}

export interface Channel {
  id: string;
  space_id: string;
  name: string;
  topic: string;
  kind: ChannelKind;
  position: number;
  category_id: string | null;
  parent_channel_id: string | null;
  bitrate_kbps: number;
  unread?: boolean;
}

export interface Member {
  space_id: string;
  user_id: string;
  role: "Owner" | "Admin" | "Member";
  nickname: string | null;
  space_avatar_blob: string | null;
  space_banner_blob: string | null;
  space_bio: string | null;
  space_avatar_decoration: string | null;
  space_profile_frame: string | null;
  custom_role_ids: string[];
  x25519_public: number[] | null;
  endpoint_hint: string | null;
  joined_at_ms: number;
}

export interface EmbedPreview {
  provider: string;
  title: string;
  description: string;
  url: string;
  color?: string;
}

export interface AttachmentRef {
  hash: string;
  filename: string;
  mime: string;
  size_bytes: number;
}

export interface StagedAttachment extends AttachmentRef {
  animated: boolean;
  previewDataUrl?: string;
}

export interface CustomEmoji {
  id: string;
  space_id: string;
  name: string;
  blob_hash: string;
  mime: string;
  animated: boolean;
  created_by: string;
  created_at_ms: number;
}

export interface CustomSticker {
  id: string;
  space_id: string;
  name: string;
  description: string;
  tags: string;
  blob_hash: string;
  mime: string;
  animated: boolean;
  created_by: string;
  created_at_ms: number;
}

export interface SoundboardClip {
  id: string;
  space_id: string;
  name: string;
  emoji: string;
  blob_hash: string;
  mime: string;
  duration_ms: number;
  volume_pct: number;
  created_by: string;
  created_at_ms: number;
}

export interface VoiceParticipant {
  space_id: string;
  channel_id: string | null;
  user_id: string;
  muted: boolean;
  deafened: boolean;
  sharing_screen: boolean;
  camera_on: boolean;
  stream_title: string | null;
}

export interface ActiveVoiceSession {
  space_id: string;
  channel_id: string;
  muted: boolean;
  deafened: boolean;
  sharing_screen: boolean;
  camera_on: boolean;
  stream_title: string | null;
  watching_broadcaster: string | null;
}

export interface VoiceStatePayload {
  session: ActiveVoiceSession | null;
  participants: VoiceParticipant[];
  speaking_user_ids: string[];
  relay_viewer_count: number;
  is_relay_tree_active: boolean;
  device_warning: string | null;
}

export interface AudioLevelEvent {
  mic_db: number;
  speaking: boolean;
}

export interface SoundboardPlayedEvent {
  space_id: string;
  channel_id: string;
  user_id: string;
  clip_id: string;
  clip_name: string;
  emoji: string;
  is_entrance: boolean;
}

export interface CaptureSourceInfo {
  id: string;
  title: string;
  app_name: string;
  is_monitor: boolean;
  width: number;
  height: number;
  thumb_url: string;
}

export interface CameraDeviceInfo {
  index: number;
  name: string;
  description: string;
}

export interface SavedClipInfo {
  hash: string;
  filename: string;
  mime: string;
  size_bytes: number;
  duration_ms: number;
  width: number;
  height: number;
  frame_count: number;
  has_audio: boolean;
}

export interface VideoStreamStats {
  width: number;
  height: number;
  fps: number;
  bitrateKbps: number;
  hopCount: number;
  isKeyframe: boolean;
}

export interface AudioDeviceInfo {
  id: string;
  name: string;
  is_default: boolean;
}

export interface AudioDevicesList {
  inputs: AudioDeviceInfo[];
  outputs: AudioDeviceInfo[];
}

export type BlobTransferState = "Pending" | "InProgress" | "Paused" | "Completed" | "Failed";

export interface BlobTransferRecord {
  blob_hash: string;
  space_id: string | null;
  filename: string;
  total_bytes: number;
  chunk_size: number;
  total_chunks: number;
  completed_chunks: number;
  state: BlobTransferState;
  updated_at_ms: number;
}

export interface BlobProgressEvent {
  hash: string;
  space_id: string | null;
  filename: string;
  bytes_transferred: number;
  total_bytes: number;
  speed_bps: number;
  completed_chunks: number;
  total_chunks: number;
  state: BlobTransferState;
  error: string | null;
}

export interface ChatMessage {
  id: string;
  space_id: string;
  channel_id: string;
  author_id: string;
  content: string;
  reply_to: string | null;
  attachments: AttachmentRef[];
  reactions: Record<string, string[]>;
  super_reactions: Record<string, string[]>;
  pinned: boolean;
  thread_id: string | null;
  poll_id: string | null;
  created_at_ms: number;
  edited_at_ms: number | null;
  deleted: boolean;
  embed?: EmbedPreview;
}

export interface RegisteredGame {
  name: string;
  process_name: string;
  enabled: boolean;
  last_played_ms: number;
  verified: boolean;
}

export interface AppConfig {
  active_theme: string;
  audio: {
    input_device: string | null;
    output_device: string | null;
    input_volume: number;
    output_volume: number;
    stream_volume?: number;
    vad_threshold_db: number;
    push_to_talk: boolean;
    rnnoise_enabled: boolean;
    opus_bitrate_kbps: number;
    entrance_sound: string | null;
    server_entrance_sounds?: Record<string, string>;
  };
  video: {
    preferred_height: number;
    preferred_fps: number;
    hardware_encoding: boolean;
    capture_system_audio: boolean;
    video_background: string;
    custom_background_blob?: string | null;
    preferred_camera_index?: number | null;
    clips_enabled: boolean;
    clip_buffer_secs: number;
  };
  keybinds?: {
    toggle_mute: string;
    toggle_deafen: string;
    push_to_talk: string;
    quick_switcher: string;
    search_messages: string;
    save_clip?: string;
  };
  general: {
    minimize_to_tray: boolean;
    start_on_boot: boolean;
    desktop_notifications: boolean;
    custom_sounds_enabled: boolean;
    show_member_list: boolean;
    reduced_motion: boolean;
  };
  registered_games: RegisteredGame[];
  profile_widgets: {
    favourite_game: string | null;
    favourite_tags: string[];
    liked_games: string[];
    wishlist_games: string[];
    connections: { service: string; label: string }[];
    show_activity_status: boolean;
  };
}

export const PERMISSIONS = {
  VIEW_CHANNELS: 1,
  SEND_MESSAGES: 2,
  MANAGE_MESSAGES: 4,
  MANAGE_CHANNELS: 8,
  MANAGE_ROLES: 16,
  MANAGE_GUILD: 32,
  KICK_MEMBERS: 64,
  CONNECT_VOICE: 128,
  SPEAK_VOICE: 256,
  STREAM_VIDEO: 512,
  USE_SOUNDBOARD: 1024,
  MANAGE_EXPRESSIONS: 2048,
  CREATE_THREADS: 4096,
  ADMINISTRATOR: 2147483648,
  DEFAULT_MEMBER_PERMISSIONS: 1 | 2 | 128 | 256 | 512 | 1024 | 4096,
} as const;

export const PERMISSION_LIST: { key: keyof typeof PERMISSIONS; label: string; desc: string }[] = [
  { key: "VIEW_CHANNELS", label: "View Channels", desc: "Read channels and see message history" },
  { key: "SEND_MESSAGES", label: "Send Messages", desc: "Post messages, replies, and polls" },
  { key: "CREATE_THREADS", label: "Create Threads", desc: "Start threads on channels and messages" },
  { key: "MANAGE_MESSAGES", label: "Manage Messages", desc: "Pin, unpin, and remove other members' messages" },
  { key: "MANAGE_CHANNELS", label: "Manage Channels", desc: "Create, edit, and delete channels and categories" },
  { key: "MANAGE_ROLES", label: "Manage Roles", desc: "Create, edit, delete, and assign guild roles" },
  { key: "MANAGE_GUILD", label: "Manage Server", desc: "Edit server name, description, and vanity invite" },
  { key: "KICK_MEMBERS", label: "Kick Members", desc: "Remove members and rotate the Space encryption key" },
  { key: "CONNECT_VOICE", label: "Connect Voice", desc: "Join voice and stage channels" },
  { key: "SPEAK_VOICE", label: "Speak Voice", desc: "Transmit audio in voice channels" },
  { key: "STREAM_VIDEO", label: "Stream Video", desc: "Share screen and webcam up to 4K 60fps" },
  { key: "USE_SOUNDBOARD", label: "Use Soundboard", desc: "Play soundboard clips in voice channels" },
  { key: "MANAGE_EXPRESSIONS", label: "Manage Expressions", desc: "Manage custom emojis, stickers, and sounds" },
  { key: "ADMINISTRATOR", label: "Administrator", desc: "Grants every permission in this server" },
];

export function hasPermission(mask: number | string | undefined, flag: number): boolean {
  if (mask === undefined) return false;
  try {
    const m = BigInt(mask);
    const f = BigInt(flag);
    const admin = BigInt(PERMISSIONS.ADMINISTRATOR);
    return (m & admin) !== 0n || (m & f) === f;
  } catch {
    return false;
  }
}

export function togglePermissionFlag(mask: number, flag: number): number {
  const m = BigInt(mask);
  const f = BigInt(flag);
  const next = (m & f) === f ? m & ~f : m | f;
  return Number(next & 0xffffffffn);
}

export interface SpaceMemberProfile {
  nickname: string | null;
  avatar_blob: string | null;
  banner_blob: string | null;
  bio: string | null;
  avatar_decoration: string | null;
  profile_frame: string | null;
  updated_at_ms: number;
}

export interface PollOption {
  text: string;
  emoji: string | null;
}

export interface Poll {
  id: string;
  space_id: string;
  channel_id: string;
  message_id: string;
  question: string;
  options: PollOption[];
  allow_multiselect: boolean;
  expires_at_ms: number | null;
  closed: boolean;
  created_at_ms: number;
  votes: Record<string, string[]>;
}

export interface TypingPeerState {
  space_id: string;
  channel_id: string;
  user_id: string;
  typing_style: string | null;
  custom_typing_text: string | null;
  expires_at_ms: number;
}

export interface SpaceSyncedPayload {
  space_id: string;
  new_events: number;
  spaces: Space[];
  profiles: Record<string, UserProfile>;
  snapshot: SpaceSnapshot;
  custom_emojis?: CustomEmoji[];
  custom_stickers?: CustomSticker[];
  soundboard_clips?: SoundboardClip[];
}

export interface TypingEventPayload {
  space_id: string;
  channel_id: string;
  user_id: string;
  typing_style: string | null;
  custom_typing_text: string | null;
}

export interface PresenceEventPayload {
  user_id: string;
  presence: PresenceStatus;
}

export interface BootstrapState {
  user_id: string;
  device_id: string;
  endpoint_id?: string;
  profile: UserProfile;
  config: AppConfig;
  spaces: Space[];
  folders: ServerFolder[];
  profiles: Record<string, UserProfile>;
  live_presences?: Record<string, PresenceStatus>;
  known_contacts?: Member[];
  custom_emojis?: CustomEmoji[];
  custom_stickers?: CustomSticker[];
  soundboard_clips?: SoundboardClip[];
  active_transfers?: BlobTransferRecord[];
}

export interface SpaceSnapshot {
  channels: Channel[];
  members: Member[];
  roles: GuildRole[];
  messages: Record<string, ChatMessage[]>;
  pinned_messages: Record<string, ChatMessage[]>;
  polls?: Record<string, Poll[]>;
  my_permissions?: number;
}

export interface ContextMenuItem {
  label: string;
  danger?: boolean;
  separatorBefore?: boolean;
  onClick: () => void;
}

export interface ContextMenuState {
  x: number;
  y: number;
  items: ContextMenuItem[];
}
