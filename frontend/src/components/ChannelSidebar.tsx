import React, { useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import {
  ChevronDown,
  CornerDownRight,
  Hash,
  HeadphoneOff,
  Mail,
  MessageSquare,
  MicOff,
  Pencil,
  Plus,
  Radio,
  UserPlus,
  Users,
  Video,
  Volume2,
} from "lucide-react";
import { Avatar } from "./Avatar";
import { blobUrl } from "../lib/bridge";
import { EASE_FLUID, SPRING_GLIDE, TRANSITION_EXIT } from "../lib/motion";
import {
  PERMISSIONS,
  hasPermission,
  type Channel,
  type ChannelKind,
  type ContextMenuItem,
  type Space,
  type UserProfile,
  type VoiceParticipant,
} from "../lib/types";

interface ChannelSidebarProps {
  mode: "home" | "guild";
  activeSpace: Space | null;
  channels: Channel[];
  dmSpaces: Space[];
  profiles: Record<string, UserProfile>;
  activeChannelId: string | null;
  activeHomeTab: "friends" | "dm";
  activeDmId: string | null;
  activeVoiceChannelId: string | null;
  voiceParticipants?: VoiceParticipant[];
  speakingUserIds?: string[];
  localProfile: UserProfile;
  myPermissions: number;
  blobRevisions?: Record<string, number>;
  onSelectChannel: (channel: Channel) => void;
  onSelectFriends: () => void;
  onSelectDm: (spaceId: string) => void;
  onOpenCreateChannel: (kind: ChannelKind) => void;
  onEditChannel: (channel: Channel) => void;
  onOpenInvite: () => void;
  onOpenServerSettings: (tab?: "overview" | "roles" | "members" | "emojis" | "stickers" | "soundboard") => void;
  onOpenDmConnect: (tab: "group" | "friend") => void;
  onOpenSettings: (tab?: string) => void;
  onSetPeerVolume?: (userId: string, gain: number) => void;
  onSetPeerMuted?: (userId: string, muted: boolean) => void;
  onContextMenu: (e: React.MouseEvent, items: ContextMenuItem[]) => void;
  onToast: (msg: string) => void;
}

function channelIcon(kind: ChannelKind) {
  switch (kind) {
    case "Voice":
      return <Volume2 size={16} />;
    case "Stage":
      return <Radio size={16} />;
    case "Forum":
      return <MessageSquare size={15} />;
    default:
      return <Hash size={16} />;
  }
}

export const ChannelSidebar: React.FC<ChannelSidebarProps> = ({
  mode,
  activeSpace,
  channels,
  dmSpaces,
  profiles,
  activeChannelId,
  activeHomeTab,
  activeDmId,
  activeVoiceChannelId,
  voiceParticipants = [],
  speakingUserIds = [],
  localProfile,
  myPermissions,
  blobRevisions,
  onSelectChannel,
  onSelectFriends,
  onSelectDm,
  onOpenCreateChannel,
  onEditChannel,
  onOpenInvite,
  onOpenServerSettings,
  onOpenDmConnect,
  onOpenSettings,
  onSetPeerVolume,
  onSetPeerMuted,
  onContextMenu,
  onToast,
}) => {
  const [dropdownOpen, setDropdownOpen] = useState(false);
  const [collapsed, setCollapsed] = useState<Record<string, boolean>>({});
  const canManageChannels = hasPermission(myPermissions, PERMISSIONS.MANAGE_CHANNELS);
  const canOpenServerSettings =
    hasPermission(myPermissions, PERMISSIONS.MANAGE_GUILD) ||
    hasPermission(myPermissions, PERMISSIONS.MANAGE_ROLES) ||
    hasPermission(myPermissions, PERMISSIONS.KICK_MEMBERS);

  if (mode === "home") {
    return (
      <aside className="channel-sidebar">
        <button
          className="dm-search-bar"
          onClick={() => onToast("Quick Switcher (Ctrl+K) lands in Phase 6!")}
        >
          Find or start a conversation
        </button>

        <div className="sidebar-scroll">
          <button
            className={`home-nav-btn${activeHomeTab === "friends" ? " active" : ""}`}
            onClick={onSelectFriends}
          >
            {activeHomeTab === "friends" && (
              <motion.span
                layoutId="home-nav-active-bg"
                className="row-active-pill"
                transition={SPRING_GLIDE}
              />
            )}
            <Users size={18} style={{ position: "relative", zIndex: 1 }} />
            <span style={{ position: "relative", zIndex: 1 }}>Friends</span>
          </button>
          <button
            className="home-nav-btn"
            onClick={() => onToast("Message Requests — 0 pending")}
          >
            <Mail size={18} />
            <span>Message Requests</span>
          </button>

          <div className="category-header" style={{ paddingTop: 18 }}>
            <span>Direct Messages</span>
            <button
              className="titlebar-btn"
              title="New DM / Group DM"
              onClick={() => onOpenDmConnect("group")}
            >
              <Plus size={14} />
            </button>
          </div>

          {dmSpaces.map((dm) => {
            const peer = dm.dm_peer_id ? profiles[dm.dm_peer_id] : null;
            const isActive = activeHomeTab === "dm" && activeDmId === dm.id;
            return (
              <button
                key={dm.id}
                className={`dm-row${isActive ? " active" : ""}`}
                onClick={() => onSelectDm(dm.id)}
                onContextMenu={(e) =>
                  onContextMenu(e, [
                    { label: "Profile", onClick: () => onSelectDm(dm.id) },
                    { label: "Call", onClick: () => onToast(`Calling ${dm.name}…`) },
                    { label: "Close DM", danger: true, separatorBefore: true, onClick: () => onToast("DM closed") },
                  ])
                }
              >
                {isActive && (
                  <motion.span
                    layoutId="home-nav-active-bg"
                    className="row-active-pill"
                    transition={SPRING_GLIDE}
                  />
                )}
                <span style={{ position: "relative", zIndex: 1, display: "flex" }}>
                  <Avatar
                    name={dm.name}
                    seed={dm.dm_peer_id ?? dm.id}
                    blobHash={peer?.avatar_blob}
                    size={32}
                    status={dm.is_group_dm ? undefined : (peer?.presence ?? "Online")}
                    decoration={peer?.avatar_decoration}
                  />
                </span>
                <div className="dm-row-meta" style={{ position: "relative", zIndex: 1 }}>
                  <div className="dm-row-name">
                    <span style={{ overflow: "hidden", textOverflow: "ellipsis" }}>
                      {dm.name}
                    </span>
                    {peer?.guild_tag && (
                      <span className="guild-tag-pill">{peer.guild_tag}</span>
                    )}
                  </div>
                  {dm.is_group_dm ? (
                    <span className="dm-row-sub">{dm.member_count ?? 3} Members</span>
                  ) : peer?.activity ? (
                    <span className="dm-row-sub">{peer.activity}</span>
                  ) : null}
                </div>
              </button>
            );
          })}
        </div>
      </aside>
    );
  }

  const customCategories = channels
    .filter((c) => c.kind === "Category")
    .sort((a, b) => a.position - b.position);
  const customCatIds = new Set(customCategories.map((c) => c.id));
  const threadsByParent = new Map<string, Channel[]>();
  for (const c of channels) {
    if (c.kind === "Thread" && c.parent_channel_id) {
      const list = threadsByParent.get(c.parent_channel_id) ?? [];
      list.push(c);
      threadsByParent.set(c.parent_channel_id, list);
    }
  }
  const isUncategorized = (c: Channel) =>
    !c.category_id || !customCatIds.has(c.category_id);

  const textChannels = channels.filter(
    (c) => c.kind === "Text" && isUncategorized(c)
  );
  const voiceChannels = channels.filter(
    (c) => c.kind === "Voice" && isUncategorized(c)
  );
  const otherChannels = channels.filter(
    (c) => (c.kind === "Stage" || c.kind === "Forum") && isUncategorized(c)
  );

  const renderCategory = (
    key: string,
    label: string,
    items: Channel[],
    createKind: ChannelKind
  ) => {
    if (items.length === 0 && key === "sf") return null;
    const isCollapsed = !!collapsed[key];
    return (
      <div key={key}>
        <div className="category-header">
          <button
            className="category-toggle"
            onClick={() => setCollapsed((p) => ({ ...p, [key]: !p[key] }))}
          >
            <ChevronDown
              size={12}
              className={`category-chevron${isCollapsed ? " collapsed" : ""}`}
            />
            <span>{label}</span>
          </button>
          {canManageChannels && (
            <button
              className="titlebar-btn"
              style={{ width: 20, height: 20 }}
              title={`Create ${createKind} Channel`}
              onClick={() => onOpenCreateChannel(createKind)}
            >
              <Plus size={14} />
            </button>
          )}
        </div>
        <AnimatePresence initial={false}>
          {!isCollapsed && (
            <motion.div
              key={`${key}-body`}
              initial={{ height: 0, opacity: 0 }}
              animate={{ height: "auto", opacity: 1, transition: { duration: 0.22, ease: EASE_FLUID } }}
              exit={{ height: 0, opacity: 0, transition: TRANSITION_EXIT }}
              style={{ overflow: "hidden" }}
            >
              {items.map((ch) => {
                const isActive =
                  ch.kind === "Voice"
                    ? activeVoiceChannelId === ch.id
                    : activeChannelId === ch.id;
                return (
                  <div key={ch.id}>
                    <button
                      className={`channel-row${isActive ? " active" : ""}`}
                      onClick={() => onSelectChannel(ch)}
                      onContextMenu={(e) =>
                        onContextMenu(e, [
                          { label: "Mark as Read", onClick: () => onToast(`Marked #${ch.name} read`) },
                          {
                            label: "Copy Channel ID",
                            onClick: () => {
                              navigator.clipboard?.writeText(ch.id);
                              onToast("Copied channel ID");
                            },
                          },
                          ...(canManageChannels
                            ? [{ label: "Edit Channel", separatorBefore: true, onClick: () => onEditChannel(ch) }]
                            : []),
                        ])
                      }
                    >
                      {isActive && ch.kind !== "Voice" && (
                        <motion.span
                          layoutId="channel-active-bg"
                          className="row-active-pill"
                          transition={SPRING_GLIDE}
                        />
                      )}
                      {ch.unread && <span className="channel-unread-dot" style={{ position: "relative", zIndex: 1 }} />}
                      <span style={{ position: "relative", zIndex: 1, display: "flex" }}>
                        {channelIcon(ch.kind)}
                      </span>
                      <span className="channel-row-name" style={{ position: "relative", zIndex: 1 }}>
                        {ch.name}
                      </span>
                      {ch.kind === "Voice" && ch.bitrate_kbps >= 256 && (
                        <span className="voice-bitrate-tag" style={{ position: "relative", zIndex: 1 }}>
                          {ch.bitrate_kbps}k
                        </span>
                      )}
                    </button>
                    {(threadsByParent.get(ch.id) ?? []).map((th) => {
                      const thActive = activeChannelId === th.id;
                      return (
                        <button
                          key={th.id}
                          className={`channel-row thread-row${thActive ? " active" : ""}`}
                          onClick={() => onSelectChannel(th)}
                        >
                          {thActive && (
                            <motion.span
                              layoutId="channel-active-bg"
                              className="row-active-pill"
                              transition={SPRING_GLIDE}
                            />
                          )}
                          <span style={{ position: "relative", zIndex: 1, display: "flex", opacity: 0.7 }}>
                            <CornerDownRight size={13} />
                          </span>
                          <span className="channel-row-name" style={{ position: "relative", zIndex: 1, fontSize: 13 }}>
                            {th.name}
                          </span>
                        </button>
                      );
                    })}
                    <AnimatePresence initial={false}>
                      {(ch.kind === "Voice" || ch.kind === "Stage") &&
                        (() => {
                          const membersInCh = voiceParticipants.filter((vp) => vp.channel_id === ch.id);
                          const shown =
                            membersInCh.length > 0
                              ? membersInCh
                              : activeVoiceChannelId === ch.id
                              ? [
                                  {
                                    space_id: ch.space_id,
                                    channel_id: ch.id,
                                    user_id: localProfile.user_id,
                                    muted: false,
                                    deafened: false,
                                    sharing_screen: false,
                                    camera_on: false,
                                    stream_title: null,
                                  },
                                ]
                              : [];
                          if (shown.length === 0) return null;
                          return (
                            <motion.div
                              initial={{ height: 0, opacity: 0 }}
                              animate={{ height: "auto", opacity: 1, transition: { duration: 0.2, ease: EASE_FLUID } }}
                              exit={{ height: 0, opacity: 0, transition: TRANSITION_EXIT }}
                              style={{ overflow: "hidden" }}
                            >
                              {shown.map((vp) => {
                                const prof = profiles[vp.user_id] ?? (vp.user_id === localProfile.user_id ? localProfile : undefined);
                                const name = prof?.display_name ?? vp.user_id.slice(0, 8);
                                const isSpeaking = speakingUserIds.includes(vp.user_id) && !vp.muted;
                                return (
                                  <div
                                    key={vp.user_id}
                                    className="voice-member-row"
                                    onClick={() => onSelectChannel(ch)}
                                    onContextMenu={(e) => {
                                      if (vp.user_id === localProfile.user_id) return;
                                      onContextMenu(e, [
                                        { label: "Mute Locally", onClick: () => onSetPeerMuted?.(vp.user_id, true) },
                                        { label: "Unmute Locally", onClick: () => onSetPeerMuted?.(vp.user_id, false) },
                                        { label: "Volume: 50%", separatorBefore: true, onClick: () => onSetPeerVolume?.(vp.user_id, 0.5) },
                                        { label: "Volume: 100%", onClick: () => onSetPeerVolume?.(vp.user_id, 1.0) },
                                        { label: "Volume: 150%", onClick: () => onSetPeerVolume?.(vp.user_id, 1.5) },
                                      ]);
                                    }}
                                  >
                                    <Avatar
                                      name={name}
                                      seed={vp.user_id}
                                      blobHash={prof?.avatar_blob}
                                      revision={prof?.avatar_blob ? blobRevisions?.[prof.avatar_blob] : undefined}
                                      size={22}
                                      speaking={isSpeaking}
                                      decoration={prof?.avatar_decoration}
                                    />
                                    <span style={{ overflow: "hidden", textOverflow: "ellipsis", flex: 1 }}>
                                      {name}
                                    </span>
                                    {vp.deafened ? (
                                      <HeadphoneOff size={12} color="var(--text-muted)" />
                                    ) : vp.muted ? (
                                      <MicOff size={12} color="var(--text-muted)" />
                                    ) : null}
                                    {vp.camera_on && <Video size={12} color="var(--green)" />}
                                    {vp.sharing_screen && <span className="live-pill">LIVE</span>}
                                  </div>
                                );
                              })}
                            </motion.div>
                          );
                        })()}
                    </AnimatePresence>
                  </div>
                );
              })}
            </motion.div>
          )}
        </AnimatePresence>
      </div>
    );
  };

  const bannerUrl = blobUrl(
    activeSpace?.banner_blob,
    activeSpace?.banner_blob ? blobRevisions?.[activeSpace.banner_blob] : undefined
  );

  return (
    <aside className="channel-sidebar">
      <div
        className={`sidebar-header${bannerUrl ? " has-banner" : ""}`}
        onClick={() => setDropdownOpen((v) => !v)}
      >
        {bannerUrl && (
          <>
            <img src={bannerUrl} alt="" className="guild-banner-img" />
            <span className="guild-banner-scrim" aria-hidden="true" />
          </>
        )}
        <span className="sidebar-header-title" style={{ position: "relative", zIndex: 1 }}>
          {activeSpace?.name ?? "Guild"}
        </span>
        <ChevronDown
          size={16}
          style={{
            position: "relative",
            zIndex: 1,
            transform: dropdownOpen ? "rotate(180deg)" : "none",
            transition: "transform 200ms cubic-bezier(0.22, 1, 0.36, 1)",
          }}
        />
        <AnimatePresence>
          {dropdownOpen && activeSpace && (
            <motion.div
              className="guild-dropdown"
              initial={{ opacity: 0, y: -6, scale: 0.96 }}
              animate={{ opacity: 1, y: 0, scale: 1, transition: { duration: 0.18, ease: EASE_FLUID } }}
              exit={{ opacity: 0, y: -4, scale: 0.97, transition: TRANSITION_EXIT }}
              onClick={(e) => e.stopPropagation()}
            >
              <button
                className="menu-item"
                onClick={() => {
                  onOpenInvite();
                  setDropdownOpen(false);
                }}
              >
                <UserPlus size={15} />
                Invite People
              </button>
              {canManageChannels && (
                <button
                  className="menu-item"
                  onClick={() => {
                    onOpenCreateChannel("Text");
                    setDropdownOpen(false);
                  }}
                >
                  <Plus size={15} />
                  Create Channel
                </button>
              )}
              <button
                className="menu-item"
                onClick={() => {
                  onOpenSettings("profile");
                  setDropdownOpen(false);
                }}
              >
                <Pencil size={15} />
                Edit Server Profile
              </button>
              {canOpenServerSettings && (
                <>
                  <div className="context-sep" />
                  <button
                    className="menu-item"
                    onClick={() => {
                      onOpenServerSettings("overview");
                      setDropdownOpen(false);
                    }}
                  >
                    Server Settings
                  </button>
                </>
              )}
            </motion.div>
          )}
        </AnimatePresence>
      </div>

      <div className="sidebar-scroll">
        {renderCategory("text", "Text Channels", textChannels, "Text")}
        {renderCategory("voice", "Voice Channels", voiceChannels, "Voice")}
        {renderCategory("sf", "Stage & Forums", otherChannels, "Stage")}
        {customCategories.map((cat) =>
          renderCategory(
            cat.id,
            cat.name,
            channels.filter((c) => c.category_id === cat.id && c.kind !== "Category" && c.kind !== "Thread"),
            "Text"
          )
        )}
      </div>
    </aside>
  );
};
