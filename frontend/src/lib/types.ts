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

export interface ChatMessage {
  id: string;
  space_id: string;
  channel_id: string;
  author_id: string;
  content: string;
  reply_to: string | null;
  attachments: { hash: string; filename: string; mime: string; size_bytes: number }[];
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
    vad_threshold_db: number;
    push_to_talk: boolean;
    rnnoise_enabled: boolean;
    opus_bitrate_kbps: number;
    entrance_sound: string | null;
  };
  video: {
    preferred_height: number;
    preferred_fps: number;
    hardware_encoding: boolean;
    capture_system_audio: boolean;
    video_background: string;
    clips_enabled: boolean;
    clip_buffer_secs: number;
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

export interface BootstrapState {
  user_id: string;
  device_id: string;
  profile: UserProfile;
  config: AppConfig;
  spaces: Space[];
  folders: ServerFolder[];
  profiles: Record<string, UserProfile>;
}

export interface SpaceSnapshot {
  channels: Channel[];
  members: Member[];
  roles: GuildRole[];
  messages: Record<string, ChatMessage[]>;
  pinned_messages: Record<string, ChatMessage[]>;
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
