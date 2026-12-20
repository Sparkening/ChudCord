import React, { useEffect, useMemo, useRef, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import { useVirtualizer } from "@tanstack/react-virtual";
import {
  BarChart3,
  Copy,
  Download,
  ExternalLink,
  FileArchive,
  Hash,
  ImagePlus,
  MessageSquare,
  MoreHorizontal,
  Pause,
  Pencil,
  Pin,
  Play,
  PlusCircle,
  Radio,
  Reply,
  RotateCcw,
  Search,
  Send,
  Smile,
  Trash2,
  Users,
  Wand2,
  X,
  Zap,
} from "lucide-react";
import {
  apiOpenBlobInSystem,
  apiPickFiles,
  apiSaveBlobAs,
  blobUrl,
  formatBytes,
  formatDateDivider,
  formatTime,
  rgbHex,
} from "../lib/bridge";
import { displayNameClass } from "../lib/customization";
import { EASE_FLUID, TRANSITION_EXIT } from "../lib/motion";
import { Avatar } from "./Avatar";
import { ExpressionPicker } from "./ExpressionPicker";
import { ClipPlayer } from "./Phase5Modals";
import {
  PERMISSIONS,
  hasPermission,
  type AttachmentRef,
  type BlobProgressEvent,
  type Channel,
  type ChatMessage,
  type ContextMenuItem,
  type CustomEmoji,
  type CustomSticker,
  type GuildRole,
  type Member,
  type Poll,
  type Space,
  type StagedAttachment,
  type TypingPeerState,
  type UserProfile,
} from "../lib/types";

const MAX_MSG_CHARS = 8000;

interface MainChatProps {
  spaceId: string;
  spaces: Space[];
  channel: Channel | null;
  messages: ChatMessage[];
  pinnedMessages: ChatMessage[];
  polls: Poll[];
  members: Member[];
  roles: GuildRole[];
  profiles: Record<string, UserProfile>;
  customEmojis: CustomEmoji[];
  customStickers: CustomSticker[];
  blobRevisions: Record<string, number>;
  blobTransfers: Record<string, BlobProgressEvent>;
  localBlobs: Record<string, boolean>;
  stagedAttachments: StagedAttachment[];
  isDragHover: boolean;
  localUserId: string;
  myPermissions: number;
  typingPeers: TypingPeerState[];
  showMemberList: boolean;
  compactMode: boolean;
  isDm: boolean;
  dmAvatarSeed?: string | null;
  onToggleMemberList: () => void;
  onSendMessage: (content: string, replyTo: string | null, attachments?: AttachmentRef[]) => Promise<void>;
  onStageAttachments: (items: StagedAttachment[]) => void;
  onRemoveStagedAttachment: (hash: string) => void;
  onOpenRemix: (src: string | null, filename: string) => void;
  onStartDownload: (spaceId: string, att: AttachmentRef) => void;
  onPauseDownload: (hash: string) => void;
  onCancelDownload: (hash: string) => void;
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

function isOnlyCustomEmojis(content: string, emojiMap: Map<string, CustomEmoji>): boolean {
  const trimmed = content.trim();
  if (!trimmed) return false;
  const parts = trimmed.split(/\s+/);
  return parts.length >= 1 && parts.length <= 5 && parts.every((p) => {
    const m = /^:([a-zA-Z0-9_]+):$/.exec(p);
    return !!m && emojiMap.has(m[1].toLowerCase());
  });
}

function renderInline(
  text: string,
  keyPrefix: string,
  emojiMap: Map<string, CustomEmoji>,
  blobRevisions: Record<string, number>,
  jumbo = false
): React.ReactNode[] {
  const tokens = text.split(/(\*\*[^*]+\*\*|`[^`]+`|\|\|[^|]+\|\||https?:\/\/\S+|:[a-zA-Z0-9_]+:)/g);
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
    if (/^:[a-zA-Z0-9_]+:$/.test(tok)) {
      const name = tok.slice(1, -1).toLowerCase();
      const ce = emojiMap.get(name);
      if (ce) {
        const src = blobUrl(ce.blob_hash, blobRevisions[ce.blob_hash]);
        if (src) {
          return (
            <img
              key={key}
              src={src}
              alt={tok}
              title={tok}
              className={`inline-custom-emoji${jumbo ? " jumbo" : ""}`}
            />
          );
        }
      }
    }
    return <React.Fragment key={key}>{tok}</React.Fragment>;
  });
}

function renderRichContent(
  content: string,
  emojiMap: Map<string, CustomEmoji>,
  blobRevisions: Record<string, number>,
  onToast: (msg: string) => void
): React.ReactNode {
  const jumbo = isOnlyCustomEmojis(content, emojiMap);
  const parts = content.split(/```(\w+)?\n?([\s\S]*?)```/g);
  if (parts.length === 1) return renderInline(content, "p", emojiMap, blobRevisions, jumbo);

  const nodes: React.ReactNode[] = [];
  for (let i = 0; i < parts.length; i += 3) {
    const text = parts[i];
    if (text) {
      nodes.push(
        <React.Fragment key={`t-${i}`}>
          {renderInline(text, `t-${i}`, emojiMap, blobRevisions, false)}
        </React.Fragment>
      );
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
  spaceId,
  spaces,
  channel,
  messages,
  pinnedMessages,
  polls,
  members,
  roles,
  profiles,
  customEmojis,
  customStickers,
  blobRevisions,
  blobTransfers,
  localBlobs,
  stagedAttachments,
  isDragHover,
  localUserId,
  myPermissions,
  typingPeers,
  showMemberList,
  compactMode,
  isDm,
  dmAvatarSeed,
  onToggleMemberList,
  onSendMessage,
  onStageAttachments,
  onRemoveStagedAttachment,
  onOpenRemix,
  onStartDownload,
  onPauseDownload,
  onCancelDownload,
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
  const [exprOpen, setExprOpen] = useState(false);
  const [exprMode, setExprMode] = useState<"composer" | "reaction">("composer");
  const [exprReactMsgId, setExprReactMsgId] = useState<string | null>(null);
  const [lightbox, setLightbox] = useState<{ src: string; filename: string; hash: string } | null>(null);
  const [htmlDragOver, setHtmlDragOver] = useState(false);
  const [acIndex, setAcIndex] = useState(0);
  const scrollRef = useRef<HTMLDivElement | null>(null);
  const lastTypingSentRef = useRef<number>(0);
  const localProfile = profiles[localUserId];

  // Phase 4 QA fix (a): allow Escape to close Image Preview lightbox cleanly
  useEffect(() => {
    if (!lightbox) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        setLightbox(null);
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [lightbox]);
  const canManageMessages = hasPermission(myPermissions, PERMISSIONS.MANAGE_MESSAGES);
  const canCreateThreads = hasPermission(myPermissions, PERMISSIONS.CREATE_THREADS);
  const canSendMessages = hasPermission(myPermissions, PERMISSIONS.SEND_MESSAGES);

  const emojiByName = useMemo(() => {
    const map = new Map<string, CustomEmoji>();
    for (const ce of customEmojis) {
      map.set(ce.name.toLowerCase(), ce);
    }
    return map;
  }, [customEmojis]);

  const spaceNameMap = useMemo(
    () => new Map(spaces.map((s) => [s.id, s.name])),
    [spaces]
  );

  // :shortcode: autocomplete detection
  const acMatch = useMemo(() => {
    const m = /(?:^|\s):([a-zA-Z0-9_]{1,})$/.exec(draft);
    if (!m) return null;
    const query = m[1].toLowerCase();
    const matches = customEmojis.filter((ce) => ce.name.toLowerCase().includes(query)).slice(0, 8);
    if (matches.length === 0) return null;
    return { tokenLen: m[1].length + 1, matches };
  }, [draft, customEmojis]);

  const insertAutocompleteEmoji = (ce: CustomEmoji) => {
    if (!acMatch) return;
    setDraft((prev) => `${prev.slice(0, prev.length - acMatch.tokenLen)}:${ce.name}: `);
    setAcIndex(0);
  };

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
    if ((!draft.trim() && stagedAttachments.length === 0) || !channel) return;
    const text = draft;
    const rep = replyTarget?.id ?? null;
    const atts: AttachmentRef[] = stagedAttachments.map((a) => ({
      hash: a.hash,
      filename: a.filename,
      mime: a.mime,
      size_bytes: a.size_bytes,
    }));
    setDraft("");
    setReplyTarget(null);
    for (const a of stagedAttachments) onRemoveStagedAttachment(a.hash);
    await onSendMessage(text, rep, atts.length > 0 ? atts : undefined);
    requestAnimationFrame(() => {
      if (scrollRef.current) {
        scrollRef.current.scrollTop = scrollRef.current.scrollHeight;
      }
    });
  };

  const renderReactionGlyph = (emoji: string) => {
    const m = /^:([a-zA-Z0-9_]+):$/.exec(emoji);
    if (m) {
      const ce = emojiByName.get(m[1].toLowerCase());
      if (ce) {
        const src = blobUrl(ce.blob_hash, blobRevisions[ce.blob_hash]);
        if (src) {
          return <img src={src} alt={emoji} className="reaction-custom-emoji" />;
        }
      }
    }
    return <span>{emoji}</span>;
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

      <div
        className="main-body-row"
        style={{ position: "relative" }}
        onDragOver={(e) => {
          if (e.dataTransfer?.types.includes("Files")) {
            e.preventDefault();
            setHtmlDragOver(true);
          }
        }}
        onDragLeave={() => setHtmlDragOver(false)}
        onDrop={(e) => {
          e.preventDefault();
          setHtmlDragOver(false);
          const files = Array.from(e.dataTransfer?.files ?? []);
          if (files.length === 0) return;
          void Promise.all(
            files.map(
              (f) =>
                new Promise<StagedAttachment>((res) => {
                  const reader = new FileReader();
                  reader.onload = () => {
                    const dataUrl = String(reader.result || "");
                    res({
                      hash: dataUrl || `drop-${Date.now()}-${f.name}`,
                      filename: f.name,
                      mime: f.type || "application/octet-stream",
                      size_bytes: f.size,
                      animated: f.type === "image/gif",
                      previewDataUrl: f.type.startsWith("image/") ? dataUrl : undefined,
                    });
                  };
                  reader.readAsDataURL(f);
                })
            )
          ).then(onStageAttachments);
        }}
      >
        <AnimatePresence>
          {(isDragHover || htmlDragOver) && (
            <motion.div
              key="dnd-overlay"
              className="drag-drop-overlay"
              initial={{ opacity: 0 }}
              animate={{ opacity: 1, transition: { duration: 0.14 } }}
              exit={{ opacity: 0, transition: { duration: 0.12 } }}
            >
              <div className="drag-drop-card">
                <Download size={28} color="var(--brand)" />
                <strong>Drop files to send over P2P</strong>
                <span>Streamed straight from disk in 256 KiB BLAKE3 chunks — 1 GB+ supported.</span>
              </div>
            </motion.div>
          )}
        </AnimatePresence>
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
                            title="Add Reaction (Global Custom & Unicode)"
                            onClick={() => {
                              setExprMode("reaction");
                              setExprReactMsgId(msg.id);
                              setExprOpen(true);
                            }}
                          >
                            <Smile size={14} />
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
                              blobRev={authorAvatarBlob ? blobRevisions[authorAvatarBlob] : undefined}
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
                              {msg.content && renderRichContent(msg.content, emojiByName, blobRevisions, onToast)}
                              {msg.edited_at_ms && <span className="msg-edited">(edited)</span>}
                            </>
                          )}
                        </div>

                        {msg.attachments && msg.attachments.length > 0 && (
                          <div className="msg-attachments">
                            {msg.attachments.map((att) => {
                              const rev = blobRevisions[att.hash];
                              const src = blobUrl(att.hash, rev);
                              const prog = blobTransfers[att.hash];
                              const isLocal =
                                localBlobs[att.hash] ||
                                att.hash.startsWith("data:") ||
                                att.hash.startsWith("http") ||
                                prog?.state === "Completed";
                              const isImg = att.mime.startsWith("image/");
                              const isVideo = att.mime.startsWith("video/");
                              const isAudio = att.mime.startsWith("audio/");

                              if (isImg && isLocal && src) {
                                return (
                                  <div key={att.hash} className="attachment-image-wrap">
                                    <img
                                      src={src}
                                      alt={att.filename}
                                      className="attachment-image"
                                      onClick={() => setLightbox({ src, filename: att.filename, hash: att.hash })}
                                    />
                                    <div className="attachment-img-actions">
                                      <button
                                        className="msg-toolbar-btn"
                                        title="Remix Image"
                                        onClick={() => onOpenRemix(src, att.filename)}
                                      >
                                        <Wand2 size={13} />
                                      </button>
                                      <button
                                        className="msg-toolbar-btn"
                                        title="Save As"
                                        onClick={() => {
                                          void apiSaveBlobAs(att.hash, att.filename).then((saved) => {
                                            if (saved) onToast(`Saved ${att.filename}`);
                                          });
                                        }}
                                      >
                                        <Download size={13} />
                                      </button>
                                    </div>
                                  </div>
                                );
                              }

                              if (isVideo && isLocal && src) {
                                if (att.mime === "video/x-msvideo" || att.filename.toLowerCase().endsWith(".avi")) {
                                  return (
                                    <div key={att.hash} className="attachment-media-wrap">
                                      <ClipPlayer src={src} filename={att.filename} hash={att.hash} compact />
                                    </div>
                                  );
                                }
                                return (
                                  <div key={att.hash} className="attachment-media-wrap">
                                    <video src={src} controls preload="metadata" className="attachment-video" />
                                    <div className="attachment-media-meta">
                                      <span>{att.filename} · {formatBytes(att.size_bytes)}</span>
                                      <button className="titlebar-btn" title="Save As" onClick={() => void apiSaveBlobAs(att.hash, att.filename)}>
                                        <Download size={13} />
                                      </button>
                                    </div>
                                  </div>
                                );
                              }

                              if (isAudio && isLocal && src) {
                                return (
                                  <div key={att.hash} className="attachment-card">
                                    <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", width: "100%" }}>
                                      <span style={{ fontWeight: 600, fontSize: 13 }}>{att.filename}</span>
                                      <span style={{ fontSize: 11.5, color: "var(--text-muted)" }}>{formatBytes(att.size_bytes)}</span>
                                    </div>
                                    <audio src={src} controls style={{ width: "100%", height: 32 }} />
                                  </div>
                                );
                              }

                              const totalBytes = prog?.total_bytes || att.size_bytes;
                              const doneBytes = prog?.bytes_transferred || 0;
                              const pct = totalBytes > 0 ? Math.min(100, Math.round((doneBytes / totalBytes) * 100)) : 0;
                              const state = prog?.state ?? (isLocal ? "Completed" : "Pending");

                              return (
                                <div key={att.hash} className="attachment-card">
                                  <div className="attachment-card-top">
                                    <FileArchive size={28} color="var(--brand)" />
                                    <div className="attachment-file-meta">
                                      <div className="attachment-filename">{att.filename}</div>
                                      <div className="attachment-filesize">
                                        {formatBytes(att.size_bytes)}
                                        {state === "InProgress" && prog && (
                                          <> · {pct}% · {formatBytes(prog.speed_bps)}/s</>
                                        )}
                                        {state === "Paused" && <> · Paused ({pct}%)</>}
                                        {state === "Failed" && (
                                          <span style={{ color: "var(--danger)" }}>
                                            {" "}· {prog?.error || "Failed"}
                                          </span>
                                        )}
                                      </div>
                                    </div>
                                    <div className="attachment-actions">
                                      {state === "InProgress" && (
                                        <>
                                          <button className="header-icon-btn" title="Pause transfer" onClick={() => onPauseDownload(att.hash)}>
                                            <Pause size={15} />
                                          </button>
                                          <button className="header-icon-btn" title="Cancel transfer" onClick={() => onCancelDownload(att.hash)}>
                                            <X size={15} />
                                          </button>
                                        </>
                                      )}
                                      {(state === "Paused" || state === "Failed") && (
                                        <>
                                          <button className="header-icon-btn" title={state === "Paused" ? "Resume transfer" : "Retry transfer"} onClick={() => onStartDownload(spaceId, att)}>
                                            {state === "Paused" ? <Play size={15} /> : <RotateCcw size={15} />}
                                          </button>
                                          <button className="header-icon-btn" title="Cancel transfer" onClick={() => onCancelDownload(att.hash)}>
                                            <X size={15} />
                                          </button>
                                        </>
                                      )}
                                      {state === "Pending" && !isLocal && (
                                        <button className="btn-brand" style={{ padding: "5px 10px", fontSize: 12, display: "inline-flex", alignItems: "center", gap: 4 }} onClick={() => onStartDownload(spaceId, att)}>
                                          <Download size={13} /> Download
                                        </button>
                                      )}
                                      {isLocal && (
                                        <>
                                          <button className="header-icon-btn" title="Open file" onClick={() => void apiOpenBlobInSystem(att.hash, att.filename)}>
                                            <ExternalLink size={15} />
                                          </button>
                                          <button
                                            className="header-icon-btn"
                                            title="Save As"
                                            onClick={() => {
                                              void apiSaveBlobAs(att.hash, att.filename).then((saved) => {
                                                if (saved) onToast(`Saved ${att.filename}`);
                                              });
                                            }}
                                          >
                                            <Download size={15} />
                                          </button>
                                        </>
                                      )}
                                    </div>
                                  </div>
                                  {(state === "InProgress" || state === "Paused") && (
                                    <div className="attachment-progress-track">
                                      <div
                                        className={`attachment-progress-fill${state === "Paused" ? " paused" : ""}`}
                                        style={{ width: `${pct}%` }}
                                      />
                                    </div>
                                  )}
                                </div>
                              );
                            })}
                          </div>
                        )}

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
                                  {renderReactionGlyph(emoji)}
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
                                  {renderReactionGlyph(emoji)}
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
            {/* :shortcode: Autocomplete Popup */}
            <AnimatePresence>
              {acMatch && (
                <motion.div
                  key="emoji-ac"
                  className="emoji-autocomplete"
                  initial={{ opacity: 0, y: 6 }}
                  animate={{ opacity: 1, y: 0, transition: { duration: 0.14, ease: EASE_FLUID } }}
                  exit={{ opacity: 0, y: 4, transition: TRANSITION_EXIT }}
                >
                  {acMatch.matches.map((ce, idx) => {
                    const src = blobUrl(ce.blob_hash, blobRevisions[ce.blob_hash]);
                    return (
                      <button
                        key={ce.id}
                        className={`emoji-ac-row${idx === acIndex % acMatch.matches.length ? " active" : ""}`}
                        onMouseEnter={() => setAcIndex(idx)}
                        onClick={() => insertAutocompleteEmoji(ce)}
                      >
                        {src && <img src={src} alt={ce.name} style={{ width: 20, height: 20, objectFit: "contain" }} />}
                        <span style={{ fontWeight: 600 }}>:{ce.name}:</span>
                        <span style={{ marginLeft: "auto", fontSize: 11, color: "var(--text-muted)" }}>
                          {spaceNameMap.get(ce.space_id) ?? "Global"}
                        </span>
                      </button>
                    );
                  })}
                </motion.div>
              )}
            </AnimatePresence>

            {/* Staged Attachments Tray */}
            <AnimatePresence>
              {stagedAttachments.length > 0 && (
                <motion.div
                  key="staged-tray"
                  className="composer-attachments-tray"
                  initial={{ opacity: 0, height: 0 }}
                  animate={{ opacity: 1, height: "auto", transition: { duration: 0.18, ease: EASE_FLUID } }}
                  exit={{ opacity: 0, height: 0, transition: TRANSITION_EXIT }}
                >
                  {stagedAttachments.map((att) => {
                    const isImg = att.mime.startsWith("image/");
                    const thumb = att.previewDataUrl ?? (isImg ? blobUrl(att.hash, blobRevisions[att.hash]) : null);
                    return (
                      <div key={att.hash} className="staged-att-card">
                        <div className="staged-att-thumb">
                          {thumb ? (
                            <img src={thumb} alt={att.filename} style={{ width: "100%", height: "100%", objectFit: "cover" }} />
                          ) : (
                            <FileArchive size={28} color="var(--brand)" />
                          )}
                        </div>
                        <div className="staged-att-name" title={att.filename}>{att.filename}</div>
                        <div className="staged-att-size">{formatBytes(att.size_bytes)}</div>
                        <div className="staged-att-actions">
                          {isImg && (
                            <button
                              className="msg-toolbar-btn"
                              title="Remix Image"
                              onClick={() => onOpenRemix(thumb, att.filename)}
                            >
                              <Wand2 size={12} />
                            </button>
                          )}
                          <button
                            className="msg-toolbar-btn"
                            title="Remove"
                            onClick={() => onRemoveStagedAttachment(att.hash)}
                          >
                            <Trash2 size={12} color="var(--danger)" />
                          </button>
                        </div>
                      </div>
                    );
                  })}
                </motion.div>
              )}
            </AnimatePresence>

            {/* Unified Global Expression Picker */}
            <ExpressionPicker
              open={exprOpen}
              mode={exprMode}
              spaces={spaces}
              customEmojis={customEmojis}
              customStickers={customStickers}
              blobRevisions={blobRevisions}
              onClose={() => setExprOpen(false)}
              onSelectEmoji={(token, isSuper) => {
                if (exprMode === "reaction" && exprReactMsgId) {
                  handleToggleRxWithPop(exprReactMsgId, token, isSuper);
                } else {
                  setDraft((prev) => `${prev}${prev && !prev.endsWith(" ") ? " " : ""}${token} `);
                }
              }}
              onSendSticker={(sticker) => {
                void onSendMessage("", replyTarget?.id ?? null, [
                  {
                    hash: sticker.blob_hash,
                    filename: `${sticker.name}.${sticker.mime === "image/gif" ? "gif" : sticker.mime === "image/webp" ? "webp" : "png"}`,
                    mime: sticker.mime,
                    size_bytes: 0,
                  },
                ]);
                setReplyTarget(null);
              }}
              onAttachGif={(att) => onStageAttachments([att])}
            />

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

            <div className={`composer-box${replyTarget || stagedAttachments.length > 0 ? " with-reply" : ""}`}>
              <button
                className="header-icon-btn"
                title="Upload 1 GB+ file via resumable P2P chunks"
                onClick={async () => {
                  const picked = await apiPickFiles(true, "all");
                  if (picked.length > 0) onStageAttachments(picked);
                }}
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
                  setAcIndex(0);
                  const now = Date.now();
                  if (e.target.value.trim() && now - lastTypingSentRef.current > 2500) {
                    lastTypingSentRef.current = now;
                    onTyping();
                  }
                }}
                onKeyDown={(e) => {
                  if (acMatch) {
                    if (e.key === "ArrowDown") {
                      e.preventDefault();
                      setAcIndex((i) => (i + 1) % acMatch.matches.length);
                      return;
                    }
                    if (e.key === "ArrowUp") {
                      e.preventDefault();
                      setAcIndex((i) => (i - 1 + acMatch.matches.length) % acMatch.matches.length);
                      return;
                    }
                    if (e.key === "Tab" || e.key === "Enter") {
                      e.preventDefault();
                      insertAutocompleteEmoji(acMatch.matches[acIndex % acMatch.matches.length]);
                      return;
                    }
                  }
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
                  onClick={() => {
                    const firstImg = stagedAttachments.find((a) => a.mime.startsWith("image/"));
                    const src = firstImg
                      ? firstImg.previewDataUrl ?? blobUrl(firstImg.hash, blobRevisions[firstImg.hash])
                      : null;
                    onOpenRemix(src, firstImg?.filename ?? "remix.png");
                  }}
                >
                  <ImagePlus size={18} />
                </button>
                <button
                  className="header-icon-btn"
                  title="Emojis, Stickers & GIFs"
                  onClick={() => {
                    setExprMode("composer");
                    setExprReactMsgId(null);
                    setExprOpen((v) => !v);
                  }}
                >
                  <Smile size={19} />
                </button>
                <button
                  className="header-icon-btn"
                  title="Send"
                  onClick={() => void handleSubmit()}
                  style={{ color: draft.trim() || stagedAttachments.length > 0 ? "var(--brand)" : undefined }}
                >
                  <Send size={17} />
                </button>
              </div>
            </div>
          </div>
        </div>
      </div>

      {/* Fullscreen Image Lightbox */}
      <AnimatePresence>
        {lightbox && (
          <motion.div
            key="lightbox-bg"
            className="lightbox-overlay"
            role="dialog"
            aria-label="Image Preview"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1, transition: { duration: 0.16 } }}
            exit={{ opacity: 0, transition: TRANSITION_EXIT }}
            onClick={() => setLightbox(null)}
          >
            <motion.div
              className="lightbox-content"
              initial={{ scale: 0.94, opacity: 0 }}
              animate={{ scale: 1, opacity: 1, transition: { duration: 0.2, ease: EASE_FLUID } }}
              exit={{ scale: 0.95, opacity: 0, transition: TRANSITION_EXIT }}
              onClick={(e) => e.stopPropagation()}
            >
              <img src={lightbox.src} alt={lightbox.filename} className="lightbox-img" />
              <div className="lightbox-bar">
                <span>{lightbox.filename}</span>
                <div style={{ display: "flex", gap: 8 }}>
                  <button
                    className="btn-secondary"
                    style={{ fontSize: 12, padding: "5px 10px", display: "inline-flex", alignItems: "center", gap: 5 }}
                    onClick={() => {
                      const target = lightbox;
                      setLightbox(null);
                      onOpenRemix(target.src, target.filename);
                    }}
                  >
                    <Wand2 size={13} /> Remix
                  </button>
                  <button
                    className="btn-brand"
                    style={{ fontSize: 12, padding: "5px 10px", display: "inline-flex", alignItems: "center", gap: 5 }}
                    onClick={() => void apiSaveBlobAs(lightbox.hash, lightbox.filename)}
                  >
                    <Download size={13} /> Save As
                  </button>
                  <button className="titlebar-btn" onClick={() => setLightbox(null)} aria-label="Close">
                    <X size={18} />
                  </button>
                </div>
              </div>
            </motion.div>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
};
