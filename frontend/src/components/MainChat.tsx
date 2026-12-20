import React, { useMemo, useRef, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import { useVirtualizer } from "@tanstack/react-virtual";
import {
  BarChart3,
  Copy,
  Hash,
  ImagePlus,
  MessageSquare,
  MoreHorizontal,
  Pencil,
  Pin,
  PlusCircle,
  Radio,
  Reply,
  Search,
  Send,
  Smile,
  Trash2,
  Users,
  X,
  Zap,
} from "lucide-react";
import { formatDateDivider, formatTime, rgbHex } from "../lib/bridge";
import { displayNameClass } from "../lib/customization";
import { EASE_FLUID, TRANSITION_EXIT } from "../lib/motion";
import { Avatar } from "./Avatar";
import {
  PERMISSIONS,
  hasPermission,
  type Channel,
  type ChatMessage,
  type ContextMenuItem,
  type GuildRole,
  type Member,
  type Poll,
  type TypingPeerState,
  type UserProfile,
} from "../lib/types";

const MAX_MSG_CHARS = 8000;

interface MainChatProps {
  spaceId: string;
  channel: Channel | null;
  messages: ChatMessage[];
  pinnedMessages: ChatMessage[];
  polls: Poll[];
  members: Member[];
  roles: GuildRole[];
  profiles: Record<string, UserProfile>;
  localUserId: string;
  myPermissions: number;
  typingPeers: TypingPeerState[];
  showMemberList: boolean;
  compactMode: boolean;
  isDm: boolean;
  dmAvatarSeed?: string | null;
  onToggleMemberList: () => void;
  onSendMessage: (content: string, replyTo: string | null) => Promise<void>;
  onEditMessage: (messageId: string, newContent: string) => Promise<void>;
  onDeleteMessage: (messageId: string) => Promise<void>;
  onTogglePin: (messageId: string, pinned: boolean) => Promise<void>;
  onCreateThread: (starterMessageId: string | null, name: string) => Promise<void>;
  onOpenCreatePoll: () => void;
  onVotePoll: (pollId: string, optionIndices: number[]) => Promise<void>;
  onTyping: () => void;
  onToggleReaction: (messageId: string, emoji: string, isSuper: boolean) => Promise<void>;
  onContextMenu: (e: React.MouseEvent, items: ContextMenuItem[]) => void;
  onToast: (msg: string) => void;
}

const SpoilerSpan: React.FC<{ text: string }> = ({ text }) => {
  const [revealed, setRevealed] = useState(false);
  return (
    <span
      className={`msg-spoiler${revealed ? " revealed" : ""}`}
      title={revealed ? "Click to hide" : "Spoiler — click to reveal"}
      onClick={() => setRevealed((r) => !r)}
    >
      {text}
    </span>
  );
};

function renderInline(text: string, keyPrefix: string): React.ReactNode[] {
  const tokens = text.split(/(\*\*[^*]+\*\*|`[^`]+`|\|\|[^|]+\|\||https?:\/\/\S+)/g);
  return tokens.map((tok, i) => {
    const key = `${keyPrefix}-${i}`;
    if (tok.startsWith("**") && tok.endsWith("**") && tok.length > 4) {
      return <strong key={key}>{tok.slice(2, -2)}</strong>;
    }
    if (tok.startsWith("`") && tok.endsWith("`") && tok.length > 2) {
      return (
        <code key={key} className="msg-code-inline">
          {tok.slice(1, -1)}
        </code>
      );
    }
    if (tok.startsWith("||") && tok.endsWith("||") && tok.length > 4) {
      return <SpoilerSpan key={key} text={tok.slice(2, -2)} />;
    }
    if (tok.startsWith("http://") || tok.startsWith("https://")) {
      return (
        <a
          key={key}
          href={tok}
          target="_blank"
          rel="noreferrer"
          style={{ color: "var(--link)", textDecoration: "none" }}
        >
          {tok}
        </a>
      );
    }
    return <React.Fragment key={key}>{tok}</React.Fragment>;
  });
}

function renderRichContent(content: string, onToast: (msg: string) => void): React.ReactNode {
  const parts = content.split(/```(\w+)?\n?([\s\S]*?)```/g);
  if (parts.length === 1) return renderInline(content, "p");

  const nodes: React.ReactNode[] = [];
  for (let i = 0; i < parts.length; i += 3) {
    const text = parts[i];
    if (text) {
      nodes.push(<React.Fragment key={`t-${i}`}>{renderInline(text, `t-${i}`)}</React.Fragment>);
    }
    if (i + 2 < parts.length) {
      const lang = parts[i + 1] || "text";
      const code = parts[i + 2].replace(/\n$/, "");
      nodes.push(
        <div key={`c-${i}`} className="msg-code-block">
          <div className="msg-code-header">
            <span>{lang}</span>
            <button
              onClick={() => {
                navigator.clipboard?.writeText(code);
                onToast("Copied code block!");
              }}
              style={{ display: "inline-flex", alignItems: "center", gap: 4, color: "var(--text-secondary)", fontSize: 11 }}
            >
              <Copy size={12} /> Copy
            </button>
          </div>
          <pre>
            <code>{code}</code>
          </pre>
        </div>
      );
    }
  }
  return nodes;
}

const TypingGlyph: React.FC<{ styleId?: string | null }> = ({ styleId }) => {
  const mode = styleId || "dots";
  if (mode === "wave") {
    return (
      <span className="typing-wave">
        <span /><span /><span /><span />
      </span>
    );
  }
  if (mode === "bars") {
    return (
      <span className="typing-bars">
        <span /><span /><span />
      </span>
    );
  }
  if (mode === "orbit") {
    return <span className="typing-orbit" />;
  }
  return (
    <span className="typing-dots">
      <span /><span /><span />
    </span>
  );
};

export const MainChat: React.FC<MainChatProps> = ({
  channel,
  messages,
  pinnedMessages,
  polls,
  members,
  roles,
  profiles,
  localUserId,
  myPermissions,
  typingPeers,
  showMemberList,
  compactMode,
  isDm,
  dmAvatarSeed,
  onToggleMemberList,
  onSendMessage,
  onEditMessage,
  onDeleteMessage,
  onTogglePin,
  onCreateThread,
  onOpenCreatePoll,
  onVotePoll,
  onTyping,
  onToggleReaction,
  onContextMenu,
  onToast,
}) => {
  const [draft, setDraft] = useState("");
  const [replyTarget, setReplyTarget] = useState<ChatMessage | null>(null);
  const [editingMsgId, setEditingMsgId] = useState<string | null>(null);
  const [editDraft, setEditDraft] = useState("");
  const [showPins, setShowPins] = useState(false);
  const [searchText, setSearchText] = useState("");
  const [poppedRx, setPoppedRx] = useState<string | null>(null);
  const scrollRef = useRef<HTMLDivElement | null>(null);
  const lastTypingSentRef = useRef<number>(0);
  const localProfile = profiles[localUserId];
  const canManageMessages = hasPermission(myPermissions, PERMISSIONS.MANAGE_MESSAGES);
  const canCreateThreads = hasPermission(myPermissions, PERMISSIONS.CREATE_THREADS);
  const canSendMessages = hasPermission(myPermissions, PERMISSIONS.SEND_MESSAGES);

  const memberByUserId = useMemo(
    () => new Map(members.map((m) => [m.user_id, m])),
    [members]
  );
  const pollByMessageId = useMemo(
    () => new Map(polls.map((p) => [p.message_id, p])),
    [polls]
  );

  const handleToggleRxWithPop = (messageId: string, emoji: string, isSuper: boolean) => {
    const key = `${messageId}-${isSuper ? "s" : "n"}-${emoji}`;
    setPoppedRx(key);
    window.setTimeout(() => setPoppedRx((curr) => (curr === key ? null : curr)), 420);
    void onToggleReaction(messageId, emoji, isSuper);
  };

  const memberRoleColor = useMemo(() => {
    const map = new Map<string, string>();
    const roleById = new Map(roles.map((r) => [r.id, r]));
    for (const m of members) {
      const top = m.custom_role_ids
        .map((id) => roleById.get(id))
        .filter((r): r is GuildRole => !!r && r.color_rgb > 0)
        .sort((a, b) => b.position - a.position)[0];
      if (top) map.set(m.user_id, rgbHex(top.color_rgb));
    }
    return map;
  }, [members, roles]);

  const filtered = useMemo(() => {
    const q = searchText.trim().toLowerCase();
    if (!q) return messages;
    return messages.filter((m) => m.content.toLowerCase().includes(q));
  }, [messages, searchText]);

  const msgById = useMemo(
    () => new Map(messages.map((m) => [m.id, m])),
    [messages]
  );

  const virtualizer = useVirtualizer({
    count: filtered.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => 68,
    overscan: 8,
  });

  const handleSubmit = async () => {
    if (!draft.trim() || !channel) return;
    const text = draft;
    const rep = replyTarget?.id ?? null;
    setDraft("");
    setReplyTarget(null);
    await onSendMessage(text, rep);
    requestAnimationFrame(() => {
      if (scrollRef.current) {
        scrollRef.current.scrollTop = scrollRef.current.scrollHeight;
      }
    });
  };

  if (!channel) {
    return (
      <div className="chat-column" style={{ alignItems: "center", justifyContent: "center", color: "var(--text-muted)" }}>
        Select a channel to start chatting.
      </div>
    );
  }

  return (
    <div className="main-pane">
      <div className="main-header">
        <div className="main-header-left">
          {isDm ? (
            <Avatar name={channel.name} seed={dmAvatarSeed ?? channel.space_id} size={22} />
          ) : channel.kind === "Stage" ? (
            <Radio size={18} color="var(--text-muted)" />
          ) : channel.kind === "Forum" ? (
            <MessageSquare size={17} color="var(--text-muted)" />
          ) : (
            <Hash size={18} color="var(--text-muted)" />
          )}
          <span className="main-header-title">{channel.name}</span>
          {channel.topic && (
            <>
              <span className="main-header-divider" />
              <span className="main-header-topic">{channel.topic}</span>
            </>
          )}
        </div>
        <div className="main-header-actions">
          <button
            className="header-icon-btn"
            title="Threads"
            onClick={() => onToast("Threads split view arrives in Phase 6")}
          >
            <MessageSquare size={17} />
          </button>
          <button
            className={`header-icon-btn${showPins ? " active" : ""}`}
            title="Pinned Messages"
            onClick={() => setShowPins((v) => !v)}
          >
            <Pin size={17} />
          </button>
          <button
            className={`header-icon-btn${showMemberList ? " active" : ""}`}
            title={isDm ? "Toggle User Profile" : "Toggle Member List"}
            onClick={onToggleMemberList}
          >
            <Users size={17} />
          </button>
          <div className="header-search">
            <input
              placeholder="Search"
              value={searchText}
              onChange={(e) => setSearchText(e.target.value)}
            />
            <Search size={13} color="var(--text-muted)" />
          </div>
        </div>
      </div>

      <div className="main-body-row">
        <div className="chat-column">
          <AnimatePresence>
            {showPins && (
              <motion.div
                key="pins-pop"
                className="pins-popover"
                initial={{ opacity: 0, y: -8, scale: 0.96 }}
                animate={{ opacity: 1, y: 0, scale: 1, transition: { duration: 0.18, ease: EASE_FLUID } }}
                exit={{ opacity: 0, y: -6, scale: 0.97, transition: TRANSITION_EXIT }}
              >
                <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
                  <strong>Pinned Messages ({pinnedMessages.length})</strong>
                  <button className="titlebar-btn" onClick={() => setShowPins(false)}>
                    <X size={14} />
                  </button>
                </div>
                {pinnedMessages.length === 0 ? (
                  <div style={{ color: "var(--text-muted)", fontSize: 13 }}>
                    No pinned messages in this channel yet.
                  </div>
                ) : (
                  pinnedMessages.map((pm) => {
                    const p = profiles[pm.author_id];
                    return (
                      <div key={pm.id} className="profile-card-section">
                        <div style={{ fontSize: 12, fontWeight: 700 }}>
                          {p?.display_name ?? "Peer"} ·{" "}
                          <span style={{ color: "var(--text-muted)", fontWeight: 400 }}>
                            {formatTime(pm.created_at_ms)}
                          </span>
                        </div>
                        <div style={{ fontSize: 13, color: "var(--text-secondary)" }}>
                          {pm.content.slice(0, 160)}
                        </div>
                      </div>
                    );
                  })
                )}
              </motion.div>
            )}
          </AnimatePresence>

          <AnimatePresence mode="wait">
            <motion.div
              ref={scrollRef}
              key={channel.id}
              className="messages-scroll"
              initial={{ opacity: 0, y: 8 }}
              animate={{ opacity: 1, y: 0, transition: { duration: 0.2, ease: EASE_FLUID } }}
              exit={{ opacity: 0, y: -4, transition: { duration: 0.11 } }}
            >
              <div style={{ padding: "20px 16px 8px" }}>
                {isDm ? (
                  <div style={{ marginBottom: 10 }}>
                    <Avatar name={channel.name} seed={dmAvatarSeed ?? channel.space_id} size={68} />
                  </div>
                ) : (
                  <div
                    style={{
                      width: 58,
                      height: 58,
                      borderRadius: "50%",
                      background: "var(--bg-elevated)",
                      display: "flex",
                      alignItems: "center",
                      justifyContent: "center",
                      marginBottom: 10,
                    }}
                  >
                    <Hash size={32} color="var(--text-primary)" />
                  </div>
                )}
                <div style={{ fontSize: 24, fontWeight: 800 }}>
                  {isDm ? channel.name : `Welcome to #${channel.name}!`}
                </div>
                <div style={{ color: "var(--text-muted)", fontSize: 14, marginTop: 4 }}>
                  {channel.topic || `This is the start of #${channel.name}.`}
                </div>
              </div>

              <div
                style={{
                  height: virtualizer.getTotalSize(),
                  width: "100%",
                  position: "relative",
                }}
              >
                {virtualizer.getVirtualItems().map((vRow) => {
                  const idx = vRow.index;
                  const msg = filtered[idx];
                  const prev = idx > 0 ? filtered[idx - 1] : null;
                  const showDate =
                    !prev ||
                    new Date(prev.created_at_ms).toDateString() !==
                      new Date(msg.created_at_ms).toDateString();
                  const grouped =
                    !compactMode &&
                    !showDate &&
                    !msg.reply_to &&
                    prev &&
                    prev.author_id === msg.author_id &&
                    msg.created_at_ms - prev.created_at_ms < 5 * 60 * 1000;
                  const author = profiles[msg.author_id];
                  const member = memberByUserId.get(msg.author_id);
                  const authorName = member?.nickname || author?.display_name || msg.author_id.slice(0, 8);
                  const authorAvatarBlob = member?.space_avatar_blob ?? author?.avatar_blob;
                  const authorDecoration = member?.space_avatar_decoration ?? author?.avatar_decoration;
                  const dnCls = displayNameClass(author?.display_name_style);
                  const roleColor = memberRoleColor.get(msg.author_id);
                  const replyMsg = msg.reply_to ? msgById.get(msg.reply_to) : null;
                  const poll = pollByMessageId.get(msg.id);
                  const rxEntries = Object.entries(msg.reactions ?? {});
                  const superEntries = Object.entries(msg.super_reactions ?? {});
                  const isOwn = msg.author_id === localUserId;
                  const canDelete = isOwn || canManageMessages;
                  const isEditing = editingMsgId === msg.id;

                  return (
                    <div
                      key={msg.id}
                      data-index={vRow.index}
                      ref={virtualizer.measureElement}
                      style={{
                        position: "absolute",
                        top: 0,
                        left: 0,
                        width: "100%",
                        transform: `translateY(${vRow.start}px)`,
                      }}
                    >
                      {showDate && (
                        <div className="date-divider">
                          {formatDateDivider(msg.created_at_ms)}
                        </div>
                      )}
                      <div
                        className={`msg-row${!grouped && !compactMode ? " cozy-first" : ""}${compactMode ? " compact" : ""}`}
                        onContextMenu={(e) => {
                          const items: ContextMenuItem[] = [
                            { label: "Reply", onClick: () => setReplyTarget(msg) },
                            { label: "Add Super Reaction ⚡", onClick: () => handleToggleRxWithPop(msg.id, "⚡", true) },
                          ];
                          if (isOwn) {
                            items.push({
                              label: "Edit Message",
                              onClick: () => {
                                setEditingMsgId(msg.id);
                                setEditDraft(msg.content);
                              },
                            });
                          }
                          if (canManageMessages) {
                            items.push({
                              label: msg.pinned ? "Unpin Message" : "Pin Message",
                              onClick: () => void onTogglePin(msg.id, !msg.pinned),
                            });
                          }
                          if (canCreateThreads) {
                            items.push({
                              label: "Create Thread",
                              onClick: () => {
                                const title = msg.content.replace(/\s+/g, " ").slice(0, 32) || "discussion";
                                void onCreateThread(msg.id, title);
                              },
                            });
                          }
                          items.push(
                            {
                              label: "Copy Text",
                              separatorBefore: true,
                              onClick: () => {
                                navigator.clipboard?.writeText(msg.content);
                                onToast("Copied message text");
                              },
                            },
                            {
                              label: "Copy Message ID",
                              onClick: () => {
                                navigator.clipboard?.writeText(msg.id);
                                onToast("Copied message ID");
                              },
                            }
                          );
                          if (canDelete) {
                            items.push({
                              label: "Delete Message",
                              danger: true,
                              separatorBefore: true,
                              onClick: () => void onDeleteMessage(msg.id),
                            });
                          }
                          onContextMenu(e, items);
                        }}
                      >
                        <div className="msg-toolbar">
                          {["🔥", "👍", "😂"].map((em) => (
                            <button
                              key={em}
                              className="msg-toolbar-btn"
                              title={`React ${em}`}
                              onClick={() => handleToggleRxWithPop(msg.id, em, false)}
                            >
                              {em}
                            </button>
                          ))}
                          <button
                            className="msg-toolbar-btn"
                            title="Super Reaction"
                            onClick={() => handleToggleRxWithPop(msg.id, "⚡", true)}
                          >
                            <Zap size={14} color="#c084fc" />
                          </button>
                          <button
                            className="msg-toolbar-btn"
                            title="Reply"
                            onClick={() => setReplyTarget(msg)}
                          >
                            <Reply size={14} />
                          </button>
                          {isOwn && (
                            <button
                              className="msg-toolbar-btn"
                              title="Edit"
                              onClick={() => {
                                setEditingMsgId(msg.id);
                                setEditDraft(msg.content);
                              }}
                            >
                              <Pencil size={13} />
                            </button>
                          )}
                          {canManageMessages && (
                            <button
                              className="msg-toolbar-btn"
                              title={msg.pinned ? "Unpin" : "Pin"}
                              onClick={() => void onTogglePin(msg.id, !msg.pinned)}
                            >
                              <Pin size={13} color={msg.pinned ? "var(--brand)" : undefined} />
                            </button>
                          )}
                          {canDelete && (
                            <button
                              className="msg-toolbar-btn"
                              title="Delete"
                              onClick={() => void onDeleteMessage(msg.id)}
                            >
                              <Trash2 size={13} color="var(--danger)" />
                            </button>
                          )}
                          <button
                            className="msg-toolbar-btn"
                            title="More"
                            onClick={(e) =>
                              onContextMenu(e, [
                                { label: "Reply", onClick: () => setReplyTarget(msg) },
                                ...(canCreateThreads
                                  ? [{
                                      label: "Create Thread",
                                      onClick: () => void onCreateThread(msg.id, msg.content.slice(0, 28) || "thread"),
                                    }]
                                  : []),
                                { label: "Copy Text", onClick: () => navigator.clipboard?.writeText(msg.content) },
                              ])
                            }
                          >
                            <MoreHorizontal size={14} />
                          </button>
                        </div>

                        {!grouped && !compactMode ? (
                          <div className="msg-avatar-col">
                            <Avatar
                              name={authorName}
                              seed={msg.author_id}
                              blobHash={authorAvatarBlob}
                              size={40}
                              decoration={authorDecoration}
                            />
                          </div>
                        ) : (
                          <span className="msg-hover-time">
                            {formatTime(msg.created_at_ms)}
                          </span>
                        )}

                        {replyMsg && (
                          <div className="msg-reply-line">
                            <strong style={{ color: "var(--text-secondary)" }}>
                              @{profiles[replyMsg.author_id]?.display_name ?? "Peer"}
                            </strong>
                            <span style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", maxWidth: 420 }}>
                              {replyMsg.content}
                            </span>
                          </div>
                        )}

                        {!grouped && !compactMode && (
                          <div className="msg-header">
                            <span
                              className={`msg-author ${dnCls}`}
                              style={!dnCls ? { color: roleColor ?? "var(--text-primary)" } : undefined}
                            >
                              {authorName}
                            </span>
                            {author?.guild_tag && (
                              <span className="guild-tag-pill">{author.guild_tag}</span>
                            )}
                            <span className="msg-timestamp">
                              {formatTime(msg.created_at_ms)}
                            </span>
                          </div>
                        )}

                        <div className="msg-content">
                          {compactMode && (
                            <strong
                              className={dnCls}
                              style={{ ...(!dnCls ? { color: roleColor ?? "var(--text-primary)" } : {}), marginRight: 6 }}
                            >
                              {authorName}
                            </strong>
                          )}
                          {isEditing ? (
                            <div className="msg-edit-box">
                              <textarea
                                className="field-textarea"
                                style={{ minHeight: 54 }}
                                value={editDraft}
                                onChange={(e) => setEditDraft(e.target.value)}
                                onKeyDown={(e) => {
                                  if (e.key === "Enter" && !e.shiftKey) {
                                    e.preventDefault();
                                    const next = editDraft.trim();
                                    if (next) void onEditMessage(msg.id, next);
                                    setEditingMsgId(null);
                                  } else if (e.key === "Escape") {
                                    setEditingMsgId(null);
                                  }
                                }}
                                autoFocus
                              />
                              <div style={{ fontSize: 11, color: "var(--text-muted)", marginTop: 4 }}>
                                escape to{" "}
                                <button style={{ color: "var(--link)" }} onClick={() => setEditingMsgId(null)}>
                                  cancel
                                </button>{" "}
                                · enter to{" "}
                                <button
                                  style={{ color: "var(--link)" }}
                                  onClick={() => {
                                    const next = editDraft.trim();
                                    if (next) void onEditMessage(msg.id, next);
                                    setEditingMsgId(null);
                                  }}
                                >
                                  save
                                </button>
                              </div>
                            </div>
                          ) : (
                            <>
                              {renderRichContent(msg.content, onToast)}
                              {msg.edited_at_ms && <span className="msg-edited">(edited)</span>}
                            </>
                          )}
                        </div>

                        {poll && (
                          <div className="poll-card">
                            <div className="poll-question">{poll.question}</div>
                            {(() => {
                              const totalVotes = Object.values(poll.votes ?? {}).reduce(
                                (sum, list) => sum + list.length,
                                0
                              );
                              return poll.options.map((opt, oIdx) => {
                                const voters = poll.votes?.[String(oIdx)] ?? [];
                                const mine = voters.includes(localUserId);
                                const pct = totalVotes > 0 ? Math.round((voters.length / totalVotes) * 100) : 0;
                                return (
                                  <button
                                    key={`${poll.id}-${oIdx}`}
                                    className={`poll-option${mine ? " voted" : ""}`}
                                    onClick={() => {
                                      let next: number[];
                                      if (poll.allow_multiselect) {
                                        const currentMine = Object.entries(poll.votes ?? {})
                                          .filter(([, users]) => users.includes(localUserId))
                                          .map(([k]) => Number(k));
                                        next = currentMine.includes(oIdx)
                                          ? currentMine.filter((i) => i !== oIdx)
                                          : [...currentMine, oIdx];
                                      } else {
                                        next = mine ? [] : [oIdx];
                                      }
                                      void onVotePoll(poll.id, next);
                                    }}
                                  >
                                    <span className="poll-option-bar" style={{ width: `${pct}%` }} />
                                    <span className="poll-option-text">
                                      {opt.emoji ? `${opt.emoji} ` : ""}
                                      {opt.text}
                                    </span>
                                    <span className="poll-option-pct">
                                      {voters.length} ({pct}%)
                                    </span>
                                  </button>
                                );
                              });
                            })()}
                            <div className="poll-meta">
                              {Object.values(poll.votes ?? {}).reduce((s, l) => s + l.length, 0)} votes
                              {poll.allow_multiselect ? " · Select multiple" : ""}
                            </div>
                          </div>
                        )}

                        {msg.embed && (
                          <div
                            className="msg-embed"
                            style={{ borderLeftColor: msg.embed.color ?? "var(--brand)" }}
                          >
                            <span className="msg-embed-provider">{msg.embed.provider}</span>
                            <a
                              className="msg-embed-title"
                              href={msg.embed.url}
                              target="_blank"
                              rel="noreferrer"
                              style={{ textDecoration: "none" }}
                            >
                              {msg.embed.title}
                            </a>
                            <span className="msg-embed-desc">{msg.embed.description}</span>
                          </div>
                        )}

                        {(rxEntries.length > 0 || superEntries.length > 0) && (
                          <div className="msg-reactions">
                            {rxEntries.map(([emoji, users]) => {
                              const popKey = `${msg.id}-n-${emoji}`;
                              return (
                                <button
                                  key={`rx-${emoji}`}
                                  className={`reaction-chip${users.includes(localUserId) ? " active" : ""}${poppedRx === popKey ? " pop" : ""}`}
                                  onClick={() => handleToggleRxWithPop(msg.id, emoji, false)}
                                >
                                  <span>{emoji}</span>
                                  <span>{users.length}</span>
                                </button>
                              );
                            })}
                            {superEntries.map(([emoji, users]) => {
                              const popKey = `${msg.id}-s-${emoji}`;
                              return (
                                <button
                                  key={`srx-${emoji}`}
                                  className={`reaction-chip super${poppedRx === popKey ? " pop burst" : ""}`}
                                  title="Super Reaction"
                                  onClick={() => handleToggleRxWithPop(msg.id, emoji, true)}
                                >
                                  <span>{emoji}</span>
                                  <span>{users.length}</span>
                                </button>
                              );
                            })}
                          </div>
                        )}
                      </div>
                    </div>
                  );
                })}
              </div>
            </motion.div>
          </AnimatePresence>

          <div className="composer-wrap">
            {/* Compact overlay typing strip tucked cleanly above the composer (never pushes bottom edge!) */}
            <AnimatePresence>
              {(typingPeers.length > 0 || draft.trim().length > 0) && (
                <motion.div
                  key="typing-strip"
                  className="typing-overlay"
                  initial={{ opacity: 0, y: 4 }}
                  animate={{ opacity: 1, y: 0, transition: { duration: 0.16, ease: EASE_FLUID } }}
                  exit={{ opacity: 0, y: 3, transition: { duration: 0.12 } }}
                >
                  {typingPeers.length > 0 ? (
                    <>
                      <TypingGlyph styleId={typingPeers[0].typing_style} />
                      <span>
                        <strong>
                          {profiles[typingPeers[0].user_id]?.display_name ?? "Peer"}
                        </strong>{" "}
                        {typingPeers[0].custom_typing_text?.trim() ||
                          (typingPeers.length > 1
                            ? `and ${typingPeers.length - 1} more are typing…`
                            : "is typing…")}
                      </span>
                    </>
                  ) : (
                    <>
                      <TypingGlyph styleId={localProfile?.typing_style} />
                      <span>
                        {localProfile?.custom_typing_text?.trim() || "Composing…"}
                      </span>
                    </>
                  )}
                </motion.div>
              )}
            </AnimatePresence>

            <AnimatePresence>
              {replyTarget && (
                <motion.div
                  initial={{ opacity: 0, height: 0 }}
                  animate={{ opacity: 1, height: "auto", transition: { duration: 0.18, ease: EASE_FLUID } }}
                  exit={{ opacity: 0, height: 0, transition: TRANSITION_EXIT }}
                  style={{ overflow: "hidden" }}
                >
                  <div className="composer-reply-bar">
                    <span>
                      Replying to{" "}
                      <strong>
                        {profiles[replyTarget.author_id]?.display_name ?? "Peer"}
                      </strong>
                    </span>
                    <button className="titlebar-btn" onClick={() => setReplyTarget(null)}>
                      <X size={14} />
                    </button>
                  </div>
                </motion.div>
              )}
            </AnimatePresence>

            <div className={`composer-box${replyTarget ? " with-reply" : ""}`}>
              <button
                className="header-icon-btn"
                title="Upload 1 GB+ file via resumable P2P chunks"
                onClick={() => onToast("1 GB+ resumable chunked uploads land in Phase 4!")}
              >
                <PlusCircle size={20} />
              </button>
              <textarea
                className="composer-input"
                rows={1}
                disabled={!canSendMessages}
                placeholder={
                  canSendMessages
                    ? `Message ${isDm ? "@" : "#"}${channel.name}`
                    : "You do not have permission to send messages here"
                }
                value={draft}
                onChange={(e) => {
                  setDraft(e.target.value);
                  const now = Date.now();
                  if (e.target.value.trim() && now - lastTypingSentRef.current > 2500) {
                    lastTypingSentRef.current = now;
                    onTyping();
                  }
                }}
                onKeyDown={(e) => {
                  if (e.key === "Enter" && !e.shiftKey) {
                    e.preventDefault();
                    void handleSubmit();
                  }
                }}
              />
              <div className="composer-tools">
                {draft.length > 0 && (
                  <span
                    className={`composer-counter${draft.length > MAX_MSG_CHARS ? " over" : draft.length > 3500 ? " warn" : ""}`}
                  >
                    {draft.length}/{MAX_MSG_CHARS}
                  </span>
                )}
                {canSendMessages && (
                  <button
                    className="header-icon-btn"
                    title="Create Poll"
                    onClick={onOpenCreatePoll}
                  >
                    <BarChart3 size={18} />
                  </button>
                )}
                <button
                  className="header-icon-btn"
                  title="Image Remix (Crop, Draw, Text, Stickers)"
                  onClick={() => onToast("Image Remix canvas editor lands in Phase 4!")}
                >
                  <ImagePlus size={18} />
                </button>
                <button
                  className="header-icon-btn"
                  title="Emojis & Stickers"
                  onClick={() => onToast("Global emoji & sticker picker lands in Phase 4!")}
                >
                  <Smile size={19} />
                </button>
                <button
                  className="header-icon-btn"
                  title="Send"
                  onClick={() => void handleSubmit()}
                  style={{ color: draft.trim() ? "var(--brand)" : undefined }}
                >
                  <Send size={17} />
                </button>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};
