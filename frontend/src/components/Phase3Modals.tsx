import React, { useEffect, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import {
  Check,
  Copy,
  Hash,
  MessageSquare,
  Pipette,
  Play,
  Plus,
  Radio,
  Shield,
  Smile,
  Sticker,
  Trash2,
  Upload,
  UserPlus,
  Users,
  Volume2,
  X,
} from "lucide-react";
import { Avatar } from "./Avatar";
import { apiPickFiles, blobUrl, rgbHex } from "../lib/bridge";
import { EASE_FLUID, SPRING_GLIDE, TRANSITION_EXIT } from "../lib/motion";
import {
  PERMISSION_LIST,
  PERMISSIONS,
  hasPermission,
  togglePermissionFlag,
  type Channel,
  type ChannelKind,
  type CustomEmoji,
  type CustomSticker,
  type GuildRole,
  type Member,
  type PollOption,
  type SoundboardClip,
  type Space,
  type UserProfile,
} from "../lib/types";

const ROLE_SWATCHES = [
  "#5865f2",
  "#3ba55d",
  "#00a8fc",
  "#eb459e",
  "#faa61a",
  "#ed4245",
  "#9b59b6",
  "#1abc9c",
  "#f1c40f",
  "#e67e22",
];

function hexToRgbInt(hex: string): number {
  const cleaned = hex.replace(/[^0-9a-fA-F]/g, "").slice(0, 6);
  const parsed = parseInt(cleaned || "5865f2", 16);
  return Number.isFinite(parsed) ? parsed : 0x5865f2;
}

// =============================================================================
// Create Server / Join via Invite Ticket Modal
// =============================================================================
interface CreateJoinServerModalProps {
  open: boolean;
  initialTab: "create" | "join";
  onClose: () => void;
  onCreate: (name: string, description: string, vanitySlug: string | null) => Promise<void>;
  onJoin: (ticket: string) => Promise<void>;
}

export const CreateJoinServerModal: React.FC<CreateJoinServerModalProps> = ({
  open,
  initialTab,
  onClose,
  onCreate,
  onJoin,
}) => {
  const [tab, setTab] = useState<"create" | "join">(initialTab);
  const [name, setName] = useState("");
  const [desc, setDesc] = useState("");
  const [vanity, setVanity] = useState("");
  const [ticket, setTicket] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (open) {
      setTab(initialTab);
      setError(null);
    }
  }, [open, initialTab]);

  const submit = async () => {
    setError(null);
    setBusy(true);
    try {
      if (tab === "create") {
        if (!name.trim()) throw new Error("Enter a server name.");
        await onCreate(name.trim(), desc.trim() || "Serverless P2P Guild", vanity.trim() || null);
        setName("");
        setDesc("");
        setVanity("");
      } else {
        if (!ticket.trim()) throw new Error("Paste a chudcord://invite/... ticket.");
        await onJoin(ticket.trim());
        setTicket("");
      }
      onClose();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <AnimatePresence>
      {open && (
        <motion.div
          key="cj-server-bg"
          className="modal-backdrop"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1, transition: { duration: 0.18 } }}
          exit={{ opacity: 0, transition: TRANSITION_EXIT }}
          onClick={onClose}
        >
          <motion.div
            className="small-modal p3-modal"
            role="dialog"
            aria-label="Create or Join Server"
            initial={{ opacity: 0, scale: 0.95, y: 12 }}
            animate={{ opacity: 1, scale: 1, y: 0, transition: { duration: 0.22, ease: EASE_FLUID } }}
            exit={{ opacity: 0, scale: 0.96, y: 8, transition: TRANSITION_EXIT }}
            onClick={(e) => e.stopPropagation()}
          >
            <div className="p3-modal-header">
              <div>
                <h2 className="p3-modal-title">
                  {tab === "create" ? "Create a Server" : "Join via Invite Ticket"}
                </h2>
                <div className="p3-modal-sub">
                  Peer-to-peer over Iroh QUIC — signed locally with Ed25519.
                </div>
              </div>
              <button className="titlebar-btn" onClick={onClose} aria-label="Close">
                <X size={18} />
              </button>
            </div>

            <div className="p3-seg-tabs">
              {(["create", "join"] as const).map((t) => (
                <button
                  key={t}
                  className={`p3-seg-tab${tab === t ? " active" : ""}`}
                  onClick={() => {
                    setTab(t);
                    setError(null);
                  }}
                >
                  {tab === t && (
                    <motion.span
                      layoutId="cj-server-tab-pill"
                      className="p3-seg-pill"
                      transition={SPRING_GLIDE}
                    />
                  )}
                  <span style={{ position: "relative", zIndex: 1 }}>
                    {t === "create" ? "Create Server" : "Join Invite"}
                  </span>
                </button>
              ))}
            </div>

            <AnimatePresence mode="wait">
              {tab === "create" ? (
                <motion.div
                  key="tab-create"
                  className="p3-form-stack"
                  initial={{ opacity: 0, y: 6 }}
                  animate={{ opacity: 1, y: 0, transition: { duration: 0.16, ease: EASE_FLUID } }}
                  exit={{ opacity: 0, y: -4, transition: { duration: 0.1 } }}
                >
                  <label className="p3-field">
                    <span className="section-kicker">Server Name</span>
                    <input
                      className="field-input"
                      placeholder="Rust Builders"
                      value={name}
                      onChange={(e) => setName(e.target.value)}
                      onKeyDown={(e) => e.key === "Enter" && void submit()}
                      autoFocus
                    />
                  </label>
                  <label className="p3-field">
                    <span className="section-kicker">Description</span>
                    <input
                      className="field-input"
                      placeholder="What is this community about?"
                      value={desc}
                      onChange={(e) => setDesc(e.target.value)}
                    />
                  </label>
                  <label className="p3-field">
                    <span className="section-kicker">Vanity Invite Label (optional)</span>
                    <input
                      className="field-input"
                      placeholder="rust-builders"
                      value={vanity}
                      onChange={(e) => setVanity(e.target.value)}
                    />
                  </label>
                </motion.div>
              ) : (
                <motion.div
                  key="tab-join"
                  className="p3-form-stack"
                  initial={{ opacity: 0, y: 6 }}
                  animate={{ opacity: 1, y: 0, transition: { duration: 0.16, ease: EASE_FLUID } }}
                  exit={{ opacity: 0, y: -4, transition: { duration: 0.1 } }}
                >
                  <label className="p3-field">
                    <span className="section-kicker">Invite Ticket</span>
                    <textarea
                      className="field-textarea"
                      style={{ minHeight: 88, fontFamily: "monospace", fontSize: 12 }}
                      placeholder="chudcord://invite/..."
                      value={ticket}
                      onChange={(e) => setTicket(e.target.value)}
                      autoFocus
                    />
                  </label>
                  <div className="p3-hint">
                    Connects directly to the inviter peer and syncs channels, roles, and history.
                  </div>
                </motion.div>
              )}
            </AnimatePresence>

            {error && <div className="p3-error">{error}</div>}

            <div className="p3-modal-footer">
              <button className="btn-secondary" onClick={onClose}>
                Cancel
              </button>
              <button className="btn-brand" disabled={busy} onClick={() => void submit()}>
                {busy ? "Working…" : tab === "create" ? "Create Server" : "Join Server"}
              </button>
            </div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
};

// =============================================================================
// Invite Ticket Modal
// =============================================================================
interface InviteModalProps {
  open: boolean;
  space: Space | null;
  blobRevisions?: Record<string, number>;
  canManageGuild: boolean;
  onGenerate: (spaceId: string, vanitySlug?: string | null) => Promise<string>;
  onClose: () => void;
  onToast: (msg: string) => void;
}

export const InviteModal: React.FC<InviteModalProps> = ({
  open,
  space,
  blobRevisions,
  canManageGuild,
  onGenerate,
  onClose,
  onToast,
}) => {
  const [vanity, setVanity] = useState("");
  const [ticket, setTicket] = useState("");
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    if (!open || !space) return;
    setVanity(space.vanity_slug ?? "");
    setCopied(false);
    void onGenerate(space.id).then(setTicket).catch((e) => onToast(String(e)));
  }, [open, space, onGenerate, onToast]);

  const regenerate = async () => {
    if (!space) return;
    const t = await onGenerate(space.id, vanity.trim() || null);
    setTicket(t);
    onToast("Updated vanity invite ticket");
  };

  const copyTicket = () => {
    if (!ticket) return;
    void navigator.clipboard?.writeText(ticket);
    setCopied(true);
    onToast("Copied invite ticket!");
    window.setTimeout(() => setCopied(false), 1800);
  };

  return (
    <AnimatePresence>
      {open && space && (
        <motion.div
          key="invite-modal-bg"
          className="modal-backdrop"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1, transition: { duration: 0.18 } }}
          exit={{ opacity: 0, transition: TRANSITION_EXIT }}
          onClick={onClose}
        >
          <motion.div
            className="small-modal p3-modal"
            role="dialog"
            aria-label="Invite People"
            initial={{ opacity: 0, scale: 0.95, y: 12 }}
            animate={{ opacity: 1, scale: 1, y: 0, transition: { duration: 0.22, ease: EASE_FLUID } }}
            exit={{ opacity: 0, scale: 0.96, y: 8, transition: TRANSITION_EXIT }}
            onClick={(e) => e.stopPropagation()}
          >
            {space.splash_blob && (
              <div className="invite-splash-banner">
                <img
                  src={blobUrl(space.splash_blob, blobRevisions?.[space.splash_blob]) ?? undefined}
                  alt={`${space.name} splash`}
                  style={{ width: "100%", height: "100%", objectFit: "cover" }}
                />
              </div>
            )}
            <div className="p3-modal-header">
              <div>
                <h2 className="p3-modal-title">Invite friends to {space.name}</h2>
                <div className="p3-modal-sub">
                  Share this encrypted P2P ticket — no server link expiration.
                </div>
              </div>
              <button className="titlebar-btn" onClick={onClose} aria-label="Close">
                <X size={18} />
              </button>
            </div>

            {canManageGuild && (
              <div className="p3-field">
                <span className="section-kicker">Vanity Invite Label</span>
                <div style={{ display: "flex", gap: 8 }}>
                  <input
                    className="field-input"
                    style={{ flex: 1 }}
                    placeholder="custom-label"
                    value={vanity}
                    onChange={(e) => setVanity(e.target.value)}
                  />
                  <button className="btn-secondary" onClick={() => void regenerate()}>
                    Apply
                  </button>
                </div>
              </div>
            )}

            <div className="p3-field">
              <span className="section-kicker">P2P Invite Ticket</span>
              <div className="p3-copy-row">
                <input
                  className="field-input"
                  style={{ flex: 1, fontFamily: "monospace", fontSize: 12 }}
                  value={ticket}
                  readOnly
                />
                <button className="btn-brand" onClick={copyTicket} style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
                  {copied ? <Check size={14} /> : <Copy size={14} />}
                  {copied ? "Copied" : "Copy"}
                </button>
              </div>
            </div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
};

// =============================================================================
// Create Group DM / Add Friend Modal
// =============================================================================
interface DmConnectModalProps {
  open: boolean;
  initialTab: "group" | "friend";
  profiles: Record<string, UserProfile>;
  localUserId: string;
  onClose: () => void;
  onCreateGroupDm: (name: string, memberIds: string[]) => Promise<void>;
  onGenerateFriendTicket: () => Promise<string>;
  onAddFriend: (ticket: string) => Promise<void>;
  onToast: (msg: string) => void;
}

export const DmConnectModal: React.FC<DmConnectModalProps> = ({
  open,
  initialTab,
  profiles,
  localUserId,
  onClose,
  onCreateGroupDm,
  onGenerateFriendTicket,
  onAddFriend,
  onToast,
}) => {
  const [tab, setTab] = useState<"group" | "friend">(initialTab);
  const [groupName, setGroupName] = useState("");
  const [selected, setSelected] = useState<string[]>([]);
  const [myTicket, setMyTicket] = useState("");
  const [peerTicket, setPeerTicket] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const peers = Object.values(profiles).filter((p) => p.user_id !== localUserId);

  useEffect(() => {
    if (!open) return;
    setTab(initialTab);
    setError(null);
    setSelected([]);
    setGroupName("");
    void onGenerateFriendTicket().then(setMyTicket).catch(() => {});
  }, [open, initialTab, onGenerateFriendTicket]);

  const togglePeer = (uid: string) => {
    setSelected((prev) =>
      prev.includes(uid) ? prev.filter((id) => id !== uid) : [...prev, uid]
    );
  };

  const submit = async () => {
    setError(null);
    setBusy(true);
    try {
      if (tab === "group") {
        if (selected.length === 0) throw new Error("Select at least one peer to invite.");
        const fallbackName = selected
          .map((id) => profiles[id]?.display_name ?? id.slice(0, 6))
          .join(", ");
        await onCreateGroupDm(groupName.trim() || fallbackName, selected);
      } else {
        if (!peerTicket.trim()) throw new Error("Paste a chudcord://user/... friend ticket.");
        await onAddFriend(peerTicket.trim());
        setPeerTicket("");
      }
      onClose();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <AnimatePresence>
      {open && (
        <motion.div
          key="dm-connect-bg"
          className="modal-backdrop"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1, transition: { duration: 0.18 } }}
          exit={{ opacity: 0, transition: TRANSITION_EXIT }}
          onClick={onClose}
        >
          <motion.div
            className="small-modal p3-modal"
            role="dialog"
            aria-label="Direct Messages and Group DM"
            initial={{ opacity: 0, scale: 0.95, y: 12 }}
            animate={{ opacity: 1, scale: 1, y: 0, transition: { duration: 0.22, ease: EASE_FLUID } }}
            exit={{ opacity: 0, scale: 0.96, y: 8, transition: TRANSITION_EXIT }}
            onClick={(e) => e.stopPropagation()}
          >
            <div className="p3-modal-header">
              <div>
                <h2 className="p3-modal-title">
                  {tab === "group" ? "Create Group DM" : "Add Friend"}
                </h2>
                <div className="p3-modal-sub">
                  End-to-end encrypted directly between peers using X25519 + XChaCha20.
                </div>
              </div>
              <button className="titlebar-btn" onClick={onClose} aria-label="Close">
                <X size={18} />
              </button>
            </div>

            <div className="p3-seg-tabs">
              {(["group", "friend"] as const).map((t) => (
                <button
                  key={t}
                  className={`p3-seg-tab${tab === t ? " active" : ""}`}
                  onClick={() => {
                    setTab(t);
                    setError(null);
                  }}
                >
                  {tab === t && (
                    <motion.span
                      layoutId="dm-connect-tab-pill"
                      className="p3-seg-pill"
                      transition={SPRING_GLIDE}
                    />
                  )}
                  <span style={{ position: "relative", zIndex: 1 }}>
                    {t === "group" ? "Group DM" : "Add Friend"}
                  </span>
                </button>
              ))}
            </div>

            <AnimatePresence mode="wait">
              {tab === "group" ? (
                <motion.div
                  key="dm-tab-group"
                  className="p3-form-stack"
                  initial={{ opacity: 0, y: 6 }}
                  animate={{ opacity: 1, y: 0, transition: { duration: 0.16, ease: EASE_FLUID } }}
                  exit={{ opacity: 0, y: -4, transition: { duration: 0.1 } }}
                >
                  <label className="p3-field">
                    <span className="section-kicker">Group Name (optional)</span>
                    <input
                      className="field-input"
                      placeholder="Late Night Squad"
                      value={groupName}
                      onChange={(e) => setGroupName(e.target.value)}
                    />
                  </label>
                  <div className="p3-field">
                    <span className="section-kicker">Select Peers ({selected.length})</span>
                    <div className="p3-peer-list">
                      {peers.length === 0 ? (
                        <div className="p3-hint" style={{ padding: 10 }}>
                          No peers discovered yet. Join a server or add a friend ticket first.
                        </div>
                      ) : (
                        peers.map((p) => {
                          const checked = selected.includes(p.user_id);
                          return (
                            <button
                              key={p.user_id}
                              type="button"
                              className={`p3-peer-item${checked ? " selected" : ""}`}
                              onClick={() => togglePeer(p.user_id)}
                            >
                              <Avatar
                                name={p.display_name}
                                seed={p.user_id}
                                blobHash={p.avatar_blob}
                                size={28}
                                status={p.presence}
                              />
                              <div style={{ flex: 1, minWidth: 0, textAlign: "left" }}>
                                <div style={{ fontWeight: 600, fontSize: 13.5 }}>{p.display_name}</div>
                                <div style={{ fontSize: 11.5, color: "var(--text-muted)" }}>{p.handle}</div>
                              </div>
                              <span className={`p3-check-box${checked ? " checked" : ""}`}>
                                {checked && <Check size={12} />}
                              </span>
                            </button>
                          );
                        })
                      )}
                    </div>
                  </div>
                </motion.div>
              ) : (
                <motion.div
                  key="dm-tab-friend"
                  className="p3-form-stack"
                  initial={{ opacity: 0, y: 6 }}
                  animate={{ opacity: 1, y: 0, transition: { duration: 0.16, ease: EASE_FLUID } }}
                  exit={{ opacity: 0, y: -4, transition: { duration: 0.1 } }}
                >
                  <div className="p3-field">
                    <span className="section-kicker">Your Friend Ticket</span>
                    <div className="p3-copy-row">
                      <input
                        className="field-input"
                        style={{ flex: 1, fontFamily: "monospace", fontSize: 12 }}
                        value={myTicket}
                        readOnly
                      />
                      <button
                        className="btn-secondary"
                        onClick={() => {
                          void navigator.clipboard?.writeText(myTicket);
                          onToast("Copied your friend ticket!");
                        }}
                      >
                        <Copy size={14} />
                      </button>
                    </div>
                  </div>
                  <label className="p3-field">
                    <span className="section-kicker">Peer Friend Ticket</span>
                    <textarea
                      className="field-textarea"
                      style={{ minHeight: 82, fontFamily: "monospace", fontSize: 12 }}
                      placeholder="chudcord://user/..."
                      value={peerTicket}
                      onChange={(e) => setPeerTicket(e.target.value)}
                      autoFocus
                    />
                  </label>
                </motion.div>
              )}
            </AnimatePresence>

            {error && <div className="p3-error">{error}</div>}

            <div className="p3-modal-footer">
              <button className="btn-secondary" onClick={onClose}>
                Cancel
              </button>
              <button className="btn-brand" disabled={busy} onClick={() => void submit()}>
                {busy
                  ? "Connecting…"
                  : tab === "group"
                  ? "Create Group DM"
                  : "Send Handshake"}
              </button>
            </div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
};

// =============================================================================
// Channel Create / Edit Modal
// =============================================================================
interface ChannelEditorModalProps {
  open: boolean;
  editing: Channel | null;
  initialKind: ChannelKind;
  categories: Channel[];
  onClose: () => void;
  onCreate: (
    name: string,
    kind: ChannelKind,
    topic: string,
    categoryId: string | null,
    bitrateKbps: number
  ) => Promise<void>;
  onUpdate: (
    channelId: string,
    name: string,
    topic: string,
    categoryId: string | null,
    position: number,
    bitrateKbps: number
  ) => Promise<void>;
  onDelete: (channelId: string) => Promise<void>;
}

const CHANNEL_KINDS: { kind: ChannelKind; label: string; icon: React.ReactNode }[] = [
  { kind: "Text", label: "Text", icon: <Hash size={15} /> },
  { kind: "Voice", label: "Voice", icon: <Volume2 size={15} /> },
  { kind: "Stage", label: "Stage", icon: <Radio size={15} /> },
  { kind: "Forum", label: "Forum", icon: <MessageSquare size={15} /> },
  { kind: "Category", label: "Category", icon: <Users size={15} /> },
];

export const ChannelEditorModal: React.FC<ChannelEditorModalProps> = ({
  open,
  editing,
  initialKind,
  categories,
  onClose,
  onCreate,
  onUpdate,
  onDelete,
}) => {
  const [kind, setKind] = useState<ChannelKind>(initialKind);
  const [name, setName] = useState("");
  const [topic, setTopic] = useState("");
  const [categoryId, setCategoryId] = useState("");
  const [bitrate, setBitrate] = useState(384);

  useEffect(() => {
    if (!open) return;
    if (editing) {
      setKind(editing.kind);
      setName(editing.name);
      setTopic(editing.topic);
      setCategoryId(editing.category_id ?? "");
      setBitrate(editing.bitrate_kbps || 384);
    } else {
      setKind(initialKind);
      setName("");
      setTopic("");
      setCategoryId("");
      setBitrate(384);
    }
  }, [open, editing, initialKind]);

  const submit = async () => {
    if (!name.trim()) return;
    const cleanName =
      kind === "Category" || kind === "Voice"
        ? name.trim()
        : name.trim().toLowerCase().replace(/\s+/g, "-");
    if (editing) {
      await onUpdate(
        editing.id,
        cleanName,
        topic.trim(),
        categoryId || null,
        editing.position,
        bitrate
      );
    } else {
      await onCreate(cleanName, kind, topic.trim(), categoryId || null, bitrate);
    }
    onClose();
  };

  return (
    <AnimatePresence>
      {open && (
        <motion.div
          key="ch-editor-bg"
          className="modal-backdrop"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1, transition: { duration: 0.18 } }}
          exit={{ opacity: 0, transition: TRANSITION_EXIT }}
          onClick={onClose}
        >
          <motion.div
            className="small-modal p3-modal"
            role="dialog"
            aria-label="Channel Settings"
            initial={{ opacity: 0, scale: 0.95, y: 12 }}
            animate={{ opacity: 1, scale: 1, y: 0, transition: { duration: 0.22, ease: EASE_FLUID } }}
            exit={{ opacity: 0, scale: 0.96, y: 8, transition: TRANSITION_EXIT }}
            onClick={(e) => e.stopPropagation()}
          >
            <div className="p3-modal-header">
              <h2 className="p3-modal-title">
                {editing ? `Edit #${editing.name}` : `Create ${kind}`}
              </h2>
              <button className="titlebar-btn" onClick={onClose} aria-label="Close">
                <X size={18} />
              </button>
            </div>

            {!editing && (
              <div className="p3-field">
                <span className="section-kicker">Channel Type</span>
                <div className="p3-kind-grid">
                  {CHANNEL_KINDS.map((k) => (
                    <button
                      key={k.kind}
                      type="button"
                      className={`p3-kind-btn${kind === k.kind ? " active" : ""}`}
                      onClick={() => setKind(k.kind)}
                    >
                      {k.icon}
                      <span>{k.label}</span>
                    </button>
                  ))}
                </div>
              </div>
            )}

            <label className="p3-field">
              <span className="section-kicker">Name</span>
              <input
                className="field-input"
                placeholder={kind === "Category" ? "Community" : "new-channel"}
                value={name}
                onChange={(e) => setName(e.target.value)}
                onKeyDown={(e) => e.key === "Enter" && void submit()}
                autoFocus
              />
            </label>

            {kind !== "Category" && (
              <>
                <label className="p3-field">
                  <span className="section-kicker">Topic</span>
                  <input
                    className="field-input"
                    placeholder="Channel description"
                    value={topic}
                    onChange={(e) => setTopic(e.target.value)}
                  />
                </label>
                {categories.length > 0 && (
                  <label className="p3-field">
                    <span className="section-kicker">Category</span>
                    <select
                      className="field-input"
                      value={categoryId}
                      onChange={(e) => setCategoryId(e.target.value)}
                    >
                      <option value="">No category</option>
                      {categories.map((c) => (
                        <option key={c.id} value={c.id}>
                          {c.name}
                        </option>
                      ))}
                    </select>
                  </label>
                )}
                {(kind === "Voice" || kind === "Stage") && (
                  <label className="p3-field">
                    <span className="section-kicker">
                      Opus Audio Bitrate — {bitrate} kbps
                    </span>
                    <input
                      type="range"
                      min={32}
                      max={384}
                      step={16}
                      value={bitrate}
                      onChange={(e) => setBitrate(Number(e.target.value))}
                    />
                  </label>
                )}
              </>
            )}

            <div className="p3-modal-footer" style={{ justifyContent: editing ? "space-between" : "flex-end" }}>
              {editing && (
                <button
                  className="btn-danger"
                  onClick={async () => {
                    await onDelete(editing.id);
                    onClose();
                  }}
                >
                  <Trash2 size={14} /> Delete Channel
                </button>
              )}
              <div style={{ display: "flex", gap: 8 }}>
                <button className="btn-secondary" onClick={onClose}>
                  Cancel
                </button>
                <button className="btn-brand" onClick={() => void submit()}>
                  {editing ? "Save Changes" : "Create"}
                </button>
              </div>
            </div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
};

// =============================================================================
// Create Poll Modal
// =============================================================================
interface CreatePollModalProps {
  open: boolean;
  onClose: () => void;
  onCreate: (
    question: string,
    options: PollOption[],
    allowMultiselect: boolean,
    durationHours: number | null
  ) => Promise<void>;
}

export const CreatePollModal: React.FC<CreatePollModalProps> = ({
  open,
  onClose,
  onCreate,
}) => {
  const [question, setQuestion] = useState("");
  const [options, setOptions] = useState(["", ""]);
  const [multi, setMulti] = useState(false);
  const [duration, setDuration] = useState<string>("24");

  useEffect(() => {
    if (open) {
      setQuestion("");
      setOptions(["", ""]);
      setMulti(false);
      setDuration("24");
    }
  }, [open]);

  const submit = async () => {
    const clean = options
      .map((o) => o.trim())
      .filter(Boolean)
      .map((text) => ({ text, emoji: null }));
    if (!question.trim() || clean.length < 2) return;
    await onCreate(question.trim(), clean, multi, duration === "none" ? null : Number(duration));
    onClose();
  };

  return (
    <AnimatePresence>
      {open && (
        <motion.div
          key="poll-modal-bg"
          className="modal-backdrop"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1, transition: { duration: 0.18 } }}
          exit={{ opacity: 0, transition: TRANSITION_EXIT }}
          onClick={onClose}
        >
          <motion.div
            className="small-modal p3-modal"
            role="dialog"
            aria-label="Create a Poll"
            initial={{ opacity: 0, scale: 0.95, y: 12 }}
            animate={{ opacity: 1, scale: 1, y: 0, transition: { duration: 0.22, ease: EASE_FLUID } }}
            exit={{ opacity: 0, scale: 0.96, y: 8, transition: TRANSITION_EXIT }}
            onClick={(e) => e.stopPropagation()}
          >
            <div className="p3-modal-header">
              <h2 className="p3-modal-title">Create a Poll</h2>
              <button className="titlebar-btn" onClick={onClose} aria-label="Close">
                <X size={18} />
              </button>
            </div>
            <label className="p3-field">
              <span className="section-kicker">Question</span>
              <input
                className="field-input"
                placeholder="What should we play tonight?"
                value={question}
                onChange={(e) => setQuestion(e.target.value)}
                autoFocus
              />
            </label>
            <div className="p3-field">
              <span className="section-kicker">Answers</span>
              <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
                {options.map((opt, idx) => (
                  <div key={idx} style={{ display: "flex", gap: 6 }}>
                    <input
                      className="field-input"
                      style={{ flex: 1 }}
                      placeholder={`Option ${idx + 1}`}
                      value={opt}
                      onChange={(e) => {
                        const next = [...options];
                        next[idx] = e.target.value;
                        setOptions(next);
                      }}
                    />
                    {options.length > 2 && (
                      <button
                        className="titlebar-btn"
                        onClick={() => setOptions(options.filter((_, i) => i !== idx))}
                      >
                        <X size={14} />
                      </button>
                    )}
                  </div>
                ))}
                {options.length < 6 && (
                  <button
                    className="btn-secondary"
                    style={{ alignSelf: "flex-start" }}
                    onClick={() => setOptions([...options, ""])}
                  >
                    <Plus size={14} /> Add Option
                  </button>
                )}
              </div>
            </div>
            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 12 }}>
              <label style={{ display: "flex", alignItems: "center", gap: 8, fontSize: 13 }}>
                <input type="checkbox" checked={multi} onChange={(e) => setMulti(e.target.checked)} />
                Allow multiple answers
              </label>
              <select className="field-input" style={{ width: 130 }} value={duration} onChange={(e) => setDuration(e.target.value)}>
                <option value="1">1 hour</option>
                <option value="8">8 hours</option>
                <option value="24">24 hours</option>
                <option value="168">7 days</option>
                <option value="none">No limit</option>
              </select>
            </div>
            <div className="p3-modal-footer">
              <button className="btn-secondary" onClick={onClose}>
                Cancel
              </button>
              <button className="btn-brand" onClick={() => void submit()}>
                Post Poll
              </button>
            </div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
};

// =============================================================================
// Server Settings Modal (Overview, Roles, Members, Emoji, Stickers)
// =============================================================================
export type ServerSettingsTab = "overview" | "roles" | "members" | "emojis" | "stickers" | "soundboard";

interface ServerSettingsModalProps {
  open: boolean;
  initialTab: ServerSettingsTab;
  space: Space | null;
  roles: GuildRole[];
  members: Member[];
  customEmojis: CustomEmoji[];
  customStickers: CustomSticker[];
  soundboardClips?: SoundboardClip[];
  blobRevisions?: Record<string, number>;
  profiles: Record<string, UserProfile>;
  localUserId: string;
  myPermissions: number;
  onClose: () => void;
  onUpdateSpace: (
    name: string,
    description: string,
    vanitySlug: string | null,
    iconBlob?: string | null,
    bannerBlob?: string | null,
    splashBlob?: string | null
  ) => Promise<void>;
  onLeaveSpace: () => Promise<void>;
  onUpsertRole: (
    roleId: string | null,
    name: string,
    colorRgb: number,
    hoisted: boolean,
    position: number,
    permissionsMask: number,
    mentionable: boolean
  ) => Promise<GuildRole>;
  onDeleteRole: (roleId: string) => Promise<void>;
  onSetMemberRoles: (targetUserId: string, roleIds: string[]) => Promise<void>;
  onKickMember: (targetUserId: string) => Promise<void>;
  onUpsertEmoji: (
    emojiId: string | null,
    name: string,
    blobHash: string,
    mime: string,
    animated: boolean
  ) => Promise<void>;
  onDeleteEmoji: (emojiId: string) => Promise<void>;
  onUpsertSticker: (
    stickerId: string | null,
    name: string,
    description: string,
    tags: string,
    blobHash: string,
    mime: string,
    animated: boolean
  ) => Promise<void>;
  onDeleteSticker: (stickerId: string) => Promise<void>;
  onUpsertSoundboard?: (
    clipId: string | null,
    name: string,
    emoji: string,
    blobHash: string,
    mime: string,
    durationMs: number,
    volumePct: number
  ) => Promise<void>;
  onDeleteSoundboard?: (clipId: string) => Promise<void>;
  onPlaySoundboard?: (clipId: string) => void;
  onToast: (msg: string) => void;
}

export const ServerSettingsModal: React.FC<ServerSettingsModalProps> = ({
  open,
  initialTab,
  space,
  roles,
  members,
  customEmojis,
  customStickers,
  soundboardClips = [],
  blobRevisions,
  profiles,
  localUserId,
  myPermissions,
  onClose,
  onUpdateSpace,
  onLeaveSpace,
  onUpsertRole,
  onDeleteRole,
  onSetMemberRoles,
  onKickMember,
  onUpsertEmoji,
  onDeleteEmoji,
  onUpsertSticker,
  onDeleteSticker,
  onUpsertSoundboard,
  onDeleteSoundboard,
  onPlaySoundboard,
  onToast,
}) => {
  const [tab, setTab] = useState<ServerSettingsTab>(initialTab);
  const [name, setName] = useState("");
  const [desc, setDesc] = useState("");
  const [vanity, setVanity] = useState("");
  const [iconBlob, setIconBlob] = useState<string | null>(null);
  const [bannerBlob, setBannerBlob] = useState<string | null>(null);
  const [splashBlob, setSplashBlob] = useState<string | null>(null);

  const [newEmojiName, setNewEmojiName] = useState("");
  const [newStickerName, setNewStickerName] = useState("");
  const [newStickerTags, setNewStickerTags] = useState("");
  const [newSbName, setNewSbName] = useState("");
  const [newSbEmoji, setNewSbEmoji] = useState("🔊");
  const [newSbVol, setNewSbVol] = useState(100);

  const [selectedRoleId, setSelectedRoleId] = useState<string | null>(null);
  const [roleName, setRoleName] = useState("");
  const [roleColor, setRoleColor] = useState("#5865f2");
  const [roleHoisted, setRoleHoisted] = useState(true);
  const [roleMentionable, setRoleMentionable] = useState(true);
  const [rolePos, setRolePos] = useState(10);
  const [rolePerms, setRolePerms] = useState<number>(PERMISSIONS.SEND_MESSAGES | PERMISSIONS.VIEW_CHANNELS);

  const canManageGuild = hasPermission(myPermissions, PERMISSIONS.MANAGE_GUILD);
  const canManageRoles = hasPermission(myPermissions, PERMISSIONS.MANAGE_ROLES);
  const canKick = hasPermission(myPermissions, PERMISSIONS.KICK_MEMBERS);
  const canManageExpr = hasPermission(myPermissions, PERMISSIONS.MANAGE_EXPRESSIONS);

  const guildEmojis = customEmojis.filter((e) => space && e.space_id === space.id);
  const guildStickers = customStickers.filter((s) => space && s.space_id === space.id);
  const guildSounds = soundboardClips.filter((c) => space && c.space_id === space.id);

  useEffect(() => {
    if (!open || !space) return;
    setTab(initialTab);
    setName(space.name);
    setDesc(space.description);
    setVanity(space.vanity_slug ?? "");
    setIconBlob(space.icon_blob);
    setBannerBlob(space.banner_blob);
    setSplashBlob(space.splash_blob);
    const first = roles[0];
    if (first) {
      setSelectedRoleId(first.id);
      setRoleName(first.name);
      setRoleColor(rgbHex(first.color_rgb));
      setRoleHoisted(first.hoisted);
      setRoleMentionable(first.mentionable);
      setRolePos(first.position);
      setRolePerms(first.permissions);
    } else {
      setSelectedRoleId(null);
      setRoleName("New Role");
      setRoleColor("#5865f2");
      setRoleHoisted(true);
      setRoleMentionable(true);
      setRolePos(10);
      setRolePerms(PERMISSIONS.VIEW_CHANNELS | PERMISSIONS.SEND_MESSAGES);
    }
  }, [open, initialTab, space, roles]);

  const selectRole = (r: GuildRole) => {
    setSelectedRoleId(r.id);
    setRoleName(r.name);
    setRoleColor(rgbHex(r.color_rgb));
    setRoleHoisted(r.hoisted);
    setRoleMentionable(r.mentionable);
    setRolePos(r.position);
    setRolePerms(r.permissions);
  };

  const startNewRole = () => {
    setSelectedRoleId(null);
    setRoleName("New Role");
    setRoleColor("#3ba55d");
    setRoleHoisted(true);
    setRoleMentionable(true);
    setRolePos(roles.length * 10 + 10);
    setRolePerms(PERMISSIONS.VIEW_CHANNELS | PERMISSIONS.SEND_MESSAGES | PERMISSIONS.CREATE_THREADS);
  };

  const saveRole = async () => {
    if (!roleName.trim()) return;
    const saved = await onUpsertRole(
      selectedRoleId,
      roleName.trim(),
      hexToRgbInt(roleColor),
      roleHoisted,
      rolePos,
      rolePerms,
      roleMentionable
    );
    setSelectedRoleId(saved.id);
    onToast(`Saved role "${saved.name}"`);
  };

  return (
    <AnimatePresence>
      {open && space && (
        <motion.div
          key="srv-settings-bg"
          className="modal-backdrop"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1, transition: { duration: 0.2, ease: EASE_FLUID } }}
          exit={{ opacity: 0, transition: TRANSITION_EXIT }}
          onClick={onClose}
        >
          <motion.div
            className="settings-modal"
            role="dialog"
            aria-label="Server Settings"
            style={{ width: "min(1060px, 92vw)", height: "min(720px, 88vh)" }}
            initial={{ opacity: 0, scale: 0.95, y: 12 }}
            animate={{ opacity: 1, scale: 1, y: 0, transition: { duration: 0.24, ease: EASE_FLUID } }}
            exit={{ opacity: 0, scale: 0.96, y: 8, transition: TRANSITION_EXIT }}
            onClick={(e) => e.stopPropagation()}
          >
            <aside className="settings-nav">
              <div className="settings-cat" style={{ paddingTop: 6, paddingBottom: 8 }}>
                {space.name}
              </div>
              {(
                [
                  { id: "overview", label: "Overview", icon: <Hash size={16} /> },
                  { id: "roles", label: "Roles", icon: <Shield size={16} /> },
                  { id: "members", label: "Members", icon: <Users size={16} /> },
                  { id: "emojis", label: "Emoji", icon: <Smile size={16} /> },
                  { id: "stickers", label: "Stickers", icon: <Sticker size={16} /> },
                  { id: "soundboard", label: "Soundboard", icon: <Volume2 size={16} /> },
                ] as const
              ).map((item) => (
                <button
                  key={item.id}
                  className={`settings-nav-item${tab === item.id ? " active" : ""}`}
                  style={{ position: "relative" }}
                  onClick={() => setTab(item.id)}
                >
                  {tab === item.id && (
                    <motion.span
                      layoutId="srv-settings-nav-pill"
                      className="row-active-pill"
                      transition={SPRING_GLIDE}
                    />
                  )}
                  <span style={{ position: "relative", zIndex: 1, display: "flex" }}>{item.icon}</span>
                  <span style={{ position: "relative", zIndex: 1 }}>{item.label}</span>
                </button>
              ))}
              <div style={{ marginTop: "auto", padding: "12px 0 0" }}>
                <button
                  className="settings-nav-item"
                  style={{ color: "var(--danger)" }}
                  onClick={async () => {
                    await onLeaveSpace();
                    onClose();
                  }}
                >
                  Leave Server
                </button>
              </div>
            </aside>

            <section className="settings-main">
              <div className="settings-topbar">
                <span>
                  {tab === "overview"
                    ? "Server Overview"
                    : tab === "roles"
                    ? "Roles & Permissions"
                    : tab === "members"
                    ? "Members"
                    : tab === "emojis"
                    ? "Emoji"
                    : tab === "stickers"
                    ? "Stickers"
                    : "Soundboard"}
                </span>
                <button className="titlebar-btn" onClick={onClose} title="Close (Esc)" aria-label="Close">
                  <X size={18} />
                </button>
              </div>

              <div className="settings-scroll">
                <AnimatePresence mode="wait">
                  {tab === "overview" && (
                    <motion.div
                      key="srv-ov"
                      className="p3-form-stack"
                      initial={{ opacity: 0, y: 8 }}
                      animate={{ opacity: 1, y: 0, transition: { duration: 0.18, ease: EASE_FLUID } }}
                      exit={{ opacity: 0, y: -6, transition: { duration: 0.1 } }}
                    >
                      <label className="p3-field">
                        <span className="section-kicker">Server Name</span>
                        <input className="field-input" value={name} disabled={!canManageGuild} onChange={(e) => setName(e.target.value)} />
                      </label>
                      <label className="p3-field">
                        <span className="section-kicker">Description</span>
                        <textarea className="field-textarea" value={desc} disabled={!canManageGuild} onChange={(e) => setDesc(e.target.value)} />
                      </label>
                      <label className="p3-field">
                        <span className="section-kicker">Vanity Invite Label</span>
                        <input className="field-input" placeholder="my-guild" value={vanity} disabled={!canManageGuild} onChange={(e) => setVanity(e.target.value)} />
                      </label>
                      <div className="p3-field">
                        <span className="section-kicker">Server Branding (PNG / GIF / WebP / APNG)</span>
                        <div className="p4-branding-grid">
                          {(
                            [
                              { label: "Server Icon", val: iconBlob, set: setIconBlob, w: 68, h: 68, radius: 18 },
                              { label: "Server Banner", val: bannerBlob, set: setBannerBlob, w: 140, h: 68, radius: 8 },
                              { label: "Invite Splash", val: splashBlob, set: setSplashBlob, w: 140, h: 68, radius: 8 },
                            ] as const
                          ).map((b) => {
                            const url = blobUrl(b.val, b.val ? blobRevisions?.[b.val] : undefined);
                            return (
                              <div key={b.label} className="p4-branding-tile">
                                <div className="p4-branding-preview" style={{ width: b.w, height: b.h, borderRadius: b.radius }}>
                                  {url ? (
                                    <img src={url} alt={b.label} style={{ width: "100%", height: "100%", objectFit: "cover" }} />
                                  ) : (
                                    <span style={{ fontSize: 10.5, color: "var(--text-muted)" }}>None</span>
                                  )}
                                </div>
                                <div style={{ fontSize: 12, fontWeight: 600 }}>{b.label}</div>
                                {canManageGuild && (
                                  <div style={{ display: "flex", gap: 4 }}>
                                    <button
                                      className="btn-secondary"
                                      style={{ fontSize: 11, padding: "4px 8px", display: "inline-flex", alignItems: "center", gap: 4 }}
                                      onClick={async () => {
                                        const picked = await apiPickFiles(false, "image");
                                        if (picked[0]) {
                                          b.set(picked[0].hash);
                                          onToast(`Staged ${b.label}: ${picked[0].filename}`);
                                        }
                                      }}
                                    >
                                      <Upload size={11} /> Upload
                                    </button>
                                    {b.val && (
                                      <button
                                        className="btn-secondary"
                                        style={{ fontSize: 11, padding: "4px 6px" }}
                                        onClick={() => b.set("")}
                                      >
                                        Clear
                                      </button>
                                    )}
                                  </div>
                                )}
                              </div>
                            );
                          })}
                        </div>
                      </div>
                      <div className="settings-card" style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
                        <div>
                          <div style={{ fontWeight: 700, fontSize: 13.5 }}>Audio & Server Capabilities</div>
                          <div style={{ fontSize: 12, color: "var(--text-muted)" }}>
                            384 kbps Opus audio, animated icons/banners, invite splashes, vanity invites, and unlimited roles & expressions enabled by default.
                          </div>
                        </div>
                        <span className="live-pill" style={{ background: "var(--brand)" }}>ACTIVE</span>
                      </div>
                      {canManageGuild && (
                        <div>
                          <button
                            className="btn-brand"
                            onClick={async () => {
                              await onUpdateSpace(
                                name,
                                desc,
                                vanity.trim() || null,
                                iconBlob === space.icon_blob ? undefined : iconBlob,
                                bannerBlob === space.banner_blob ? undefined : bannerBlob,
                                splashBlob === space.splash_blob ? undefined : splashBlob
                              );
                              onToast("Saved server settings!");
                            }}
                          >
                            Save Changes
                          </button>
                        </div>
                      )}
                    </motion.div>
                  )}

                  {tab === "roles" && (
                    <motion.div
                      key="srv-roles"
                      className="p3-roles-grid"
                      initial={{ opacity: 0, y: 8 }}
                      animate={{ opacity: 1, y: 0, transition: { duration: 0.18, ease: EASE_FLUID } }}
                      exit={{ opacity: 0, y: -6, transition: { duration: 0.1 } }}
                    >
                      <div className="p3-roles-list">
                        {canManageRoles && (
                          <button className="btn-brand" style={{ width: "100%", display: "inline-flex", alignItems: "center", justifyContent: "center", gap: 6 }} onClick={startNewRole}>
                            <Plus size={14} /> Create Role
                          </button>
                        )}
                        {roles
                          .slice()
                          .sort((a, b) => b.position - a.position)
                          .map((r) => (
                            <button
                              key={r.id}
                              className={`p3-role-row${selectedRoleId === r.id ? " active" : ""}`}
                              onClick={() => selectRole(r)}
                            >
                              <span className="p3-role-dot" style={{ background: rgbHex(r.color_rgb) }} />
                              <span style={{ overflow: "hidden", textOverflow: "ellipsis" }}>{r.name}</span>
                            </button>
                          ))}
                      </div>

                      <div className="p3-form-stack">
                        <div style={{ display: "flex", gap: 10, alignItems: "flex-end" }}>
                          <label className="p3-field" style={{ flex: 1 }}>
                            <span className="section-kicker">Role Name</span>
                            <input className="field-input" value={roleName} disabled={!canManageRoles} onChange={(e) => setRoleName(e.target.value)} />
                          </label>
                          <label className="p3-field" style={{ width: 90 }}>
                            <span className="section-kicker">Priority</span>
                            <input className="field-input" type="number" value={rolePos} disabled={!canManageRoles} onChange={(e) => setRolePos(Number(e.target.value))} />
                          </label>
                        </div>

                        <div className="p3-field">
                          <span className="section-kicker">Role Colour</span>
                          <div style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap" }}>
                            {ROLE_SWATCHES.map((sw) => (
                              <button
                                key={sw}
                                type="button"
                                disabled={!canManageRoles}
                                className={`p3-swatch${roleColor.toLowerCase() === sw ? " active" : ""}`}
                                style={{ background: sw }}
                                onClick={() => setRoleColor(sw)}
                              />
                            ))}
                            <label className="color-swatch-trigger" title="Custom role color" style={{ opacity: canManageRoles ? 1 : 0.6 }}>
                              <span className="color-swatch-dot" style={{ background: roleColor }} />
                              <span style={{ fontFamily: "monospace", fontSize: 11 }}>{roleColor.toUpperCase()}</span>
                              <Pipette size={11} color="var(--text-muted)" />
                              <input
                                type="color"
                                disabled={!canManageRoles}
                                value={roleColor}
                                onChange={(e) => setRoleColor(e.target.value)}
                              />
                            </label>
                          </div>
                        </div>

                        <div style={{ display: "flex", gap: 16 }}>
                          <label style={{ display: "flex", alignItems: "center", gap: 7, fontSize: 13 }}>
                            <input type="checkbox" disabled={!canManageRoles} checked={roleHoisted} onChange={(e) => setRoleHoisted(e.target.checked)} />
                            Display separately (hoisted)
                          </label>
                          <label style={{ display: "flex", alignItems: "center", gap: 7, fontSize: 13 }}>
                            <input type="checkbox" disabled={!canManageRoles} checked={roleMentionable} onChange={(e) => setRoleMentionable(e.target.checked)} />
                            Mentionable
                          </label>
                        </div>

                        <div className="p3-field">
                          <span className="section-kicker">Permissions</span>
                          <div className="p3-perm-list">
                            {PERMISSION_LIST.map((p) => {
                              const flag = PERMISSIONS[p.key];
                              const checked = (BigInt(rolePerms) & BigInt(flag)) === BigInt(flag);
                              return (
                                <label key={p.key} className="p3-perm-row">
                                  <div>
                                    <div style={{ fontWeight: 600, fontSize: 13 }}>{p.label}</div>
                                    <div style={{ fontSize: 11.5, color: "var(--text-muted)" }}>{p.desc}</div>
                                  </div>
                                  <input
                                    type="checkbox"
                                    disabled={!canManageRoles}
                                    checked={checked}
                                    onChange={() => setRolePerms((prev) => togglePermissionFlag(prev, flag))}
                                  />
                                </label>
                              );
                            })}
                          </div>
                        </div>

                        {canManageRoles && (
                          <div style={{ display: "flex", justifyContent: "space-between", gap: 8 }}>
                            {selectedRoleId ? (
                              <button
                                className="btn-danger"
                                onClick={async () => {
                                  await onDeleteRole(selectedRoleId);
                                  startNewRole();
                                  onToast("Deleted role");
                                }}
                              >
                                <Trash2 size={14} /> Delete Role
                              </button>
                            ) : (
                              <span />
                            )}
                            <button className="btn-brand" onClick={() => void saveRole()}>
                              Save Role
                            </button>
                          </div>
                        )}
                      </div>
                    </motion.div>
                  )}

                  {tab === "members" && (
                    <motion.div
                      key="srv-members"
                      className="p3-form-stack"
                      initial={{ opacity: 0, y: 8 }}
                      animate={{ opacity: 1, y: 0, transition: { duration: 0.18, ease: EASE_FLUID } }}
                      exit={{ opacity: 0, y: -6, transition: { duration: 0.1 } }}
                    >
                      {members.map((m) => {
                        const p = profiles[m.user_id];
                        const displayName = m.nickname || p?.display_name || m.user_id.slice(0, 8);
                        const isOwner = m.user_id === space.owner_id;
                        return (
                          <div key={m.user_id} className="settings-card" style={{ display: "flex", flexDirection: "column", gap: 10 }}>
                            <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 10 }}>
                              <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
                                <Avatar
                                  name={displayName}
                                  seed={m.user_id}
                                  blobHash={m.space_avatar_blob ?? p?.avatar_blob}
                                  size={34}
                                  status={p?.presence ?? "Online"}
                                />
                                <div>
                                  <div style={{ fontWeight: 700, fontSize: 14 }}>
                                    {displayName} {isOwner && <span className="guild-tag-pill">OWNER</span>}
                                  </div>
                                  <div style={{ fontSize: 11.5, color: "var(--text-muted)" }}>{p?.handle ?? m.user_id.slice(0, 12)}</div>
                                </div>
                              </div>
                              {canKick && !isOwner && m.user_id !== localUserId && (
                                <button
                                  className="btn-danger"
                                  onClick={async () => {
                                    await onKickMember(m.user_id);
                                    onToast(`Kicked ${displayName} & rotated SpaceKey`);
                                  }}
                                >
                                  Kick
                                </button>
                              )}
                            </div>
                            <div style={{ display: "flex", flexWrap: "wrap", gap: 6 }}>
                              {roles.map((r) => {
                                const assigned = m.custom_role_ids.includes(r.id);
                                return (
                                  <button
                                    key={r.id}
                                    type="button"
                                    disabled={!canManageRoles}
                                    className={`p3-role-chip${assigned ? " active" : ""}`}
                                    style={{ borderColor: assigned ? rgbHex(r.color_rgb) : undefined }}
                                    onClick={() => {
                                      const next = assigned
                                        ? m.custom_role_ids.filter((id) => id !== r.id)
                                        : [...m.custom_role_ids, r.id];
                                      void onSetMemberRoles(m.user_id, next);
                                    }}
                                  >
                                    <span className="p3-role-dot" style={{ background: rgbHex(r.color_rgb) }} />
                                    {r.name}
                                  </button>
                                );
                              })}
                              {roles.length === 0 && (
                                <span style={{ fontSize: 12, color: "var(--text-muted)" }}>
                                  No custom roles yet. Create one in the Roles tab.
                                </span>
                              )}
                            </div>
                          </div>
                        );
                      })}
                    </motion.div>
                  )}

                  {tab === "emojis" && (
                    <motion.div
                      key="srv-emojis"
                      className="p3-form-stack"
                      initial={{ opacity: 0, y: 8 }}
                      animate={{ opacity: 1, y: 0, transition: { duration: 0.18, ease: EASE_FLUID } }}
                      exit={{ opacity: 0, y: -6, transition: { duration: 0.1 } }}
                    >
                      <div className="settings-card" style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 12, flexWrap: "wrap" }}>
                        <div>
                          <div style={{ fontWeight: 700, fontSize: 14 }}>Server Emoji ({guildEmojis.length})</div>
                          <div style={{ fontSize: 12, color: "var(--text-muted)" }}>
                            Upload static or animated PNG, GIF, WebP, or APNG emojis. Usable globally across every server, DM, and custom status.
                          </div>
                        </div>
                        {canManageExpr && (
                          <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
                            <input
                              className="field-input"
                              style={{ width: 150 }}
                              placeholder="emoji_name"
                              value={newEmojiName}
                              onChange={(e) => setNewEmojiName(e.target.value)}
                            />
                            <button
                              className="btn-brand"
                              style={{ display: "inline-flex", alignItems: "center", gap: 6 }}
                              onClick={async () => {
                                const picked = await apiPickFiles(false, "image");
                                if (!picked[0]) return;
                                const f = picked[0];
                                const base = newEmojiName.trim() || f.filename.replace(/\.[^.]+$/, "");
                                await onUpsertEmoji(null, base, f.hash, f.mime, f.animated);
                                setNewEmojiName("");
                                onToast(`Uploaded :${base.toLowerCase().replace(/[^a-z0-9_]/g, "_")}:`);
                              }}
                            >
                              <Upload size={14} /> Upload Emoji
                            </button>
                          </div>
                        )}
                      </div>

                      {guildEmojis.length === 0 ? (
                        <div style={{ color: "var(--text-muted)", fontSize: 13, padding: 12 }}>
                          No custom emojis in this server yet.
                        </div>
                      ) : (
                        <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
                          {guildEmojis.map((em) => {
                            const url = blobUrl(em.blob_hash, blobRevisions?.[em.blob_hash]);
                            return (
                              <div key={em.id} className="p4-expr-row">
                                <div className="p4-expr-thumb">
                                  {url && <img src={url} alt={em.name} style={{ width: 32, height: 32, objectFit: "contain" }} />}
                                </div>
                                <div style={{ flex: 1, minWidth: 0 }}>
                                  <input
                                    className="field-input"
                                    style={{ maxWidth: 200, padding: "4px 8px", fontFamily: "monospace", fontSize: 12.5 }}
                                    defaultValue={em.name}
                                    disabled={!canManageExpr}
                                    onBlur={(e) => {
                                      const next = e.target.value.trim();
                                      if (next && next !== em.name) {
                                        void onUpsertEmoji(em.id, next, em.blob_hash, em.mime, em.animated);
                                      }
                                    }}
                                  />
                                  <span style={{ fontSize: 11.5, color: "var(--text-muted)", marginLeft: 8 }}>
                                    {em.animated ? "Animated" : "Static"} · {em.mime}
                                  </span>
                                </div>
                                {canManageExpr && (
                                  <button
                                    className="btn-danger"
                                    style={{ padding: "5px 8px" }}
                                    onClick={() => void onDeleteEmoji(em.id)}
                                    title="Delete Emoji"
                                  >
                                    <Trash2 size={14} />
                                  </button>
                                )}
                              </div>
                            );
                          })}
                        </div>
                      )}
                    </motion.div>
                  )}

                  {tab === "stickers" && (
                    <motion.div
                      key="srv-stickers"
                      className="p3-form-stack"
                      initial={{ opacity: 0, y: 8 }}
                      animate={{ opacity: 1, y: 0, transition: { duration: 0.18, ease: EASE_FLUID } }}
                      exit={{ opacity: 0, y: -6, transition: { duration: 0.1 } }}
                    >
                      <div className="settings-card" style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 12, flexWrap: "wrap" }}>
                        <div>
                          <div style={{ fontWeight: 700, fontSize: 14 }}>Server Stickers ({guildStickers.length})</div>
                          <div style={{ fontSize: 12, color: "var(--text-muted)" }}>
                            Upload PNG, GIF, WebP, or APNG stickers usable in every server and DM.
                          </div>
                        </div>
                        {canManageExpr && (
                          <div style={{ display: "flex", gap: 8, alignItems: "center", flexWrap: "wrap" }}>
                            <input
                              className="field-input"
                              style={{ width: 130 }}
                              placeholder="Sticker name"
                              value={newStickerName}
                              onChange={(e) => setNewStickerName(e.target.value)}
                            />
                            <input
                              className="field-input"
                              style={{ width: 110 }}
                              placeholder="tags"
                              value={newStickerTags}
                              onChange={(e) => setNewStickerTags(e.target.value)}
                            />
                            <button
                              className="btn-brand"
                              style={{ display: "inline-flex", alignItems: "center", gap: 6 }}
                              onClick={async () => {
                                const picked = await apiPickFiles(false, "image");
                                if (!picked[0]) return;
                                const f = picked[0];
                                const base = newStickerName.trim() || f.filename.replace(/\.[^.]+$/, "");
                                await onUpsertSticker(null, base, "", newStickerTags.trim(), f.hash, f.mime, f.animated);
                                setNewStickerName("");
                                setNewStickerTags("");
                                onToast(`Uploaded sticker "${base}"`);
                              }}
                            >
                              <Upload size={14} /> Upload Sticker
                            </button>
                          </div>
                        )}
                      </div>

                      {guildStickers.length === 0 ? (
                        <div style={{ color: "var(--text-muted)", fontSize: 13, padding: 12 }}>
                          No custom stickers in this server yet.
                        </div>
                      ) : (
                        <div className="p4-sticker-admin-grid">
                          {guildStickers.map((st) => {
                            const url = blobUrl(st.blob_hash, blobRevisions?.[st.blob_hash]);
                            return (
                              <div key={st.id} className="settings-card p4-sticker-card">
                                {url && <img src={url} alt={st.name} style={{ width: 72, height: 72, objectFit: "contain" }} />}
                                <div style={{ fontWeight: 700, fontSize: 13 }}>{st.name}</div>
                                <div style={{ fontSize: 11, color: "var(--text-muted)" }}>
                                  {st.animated ? "Animated" : "Static"}{st.tags ? ` · ${st.tags}` : ""}
                                </div>
                                {canManageExpr && (
                                  <button
                                    className="btn-danger"
                                    style={{ fontSize: 11, padding: "4px 8px", marginTop: 4 }}
                                    onClick={() => void onDeleteSticker(st.id)}
                                  >
                                    <Trash2 size={12} /> Delete
                                  </button>
                                )}
                              </div>
                            );
                          })}
                        </div>
                      )}
                    </motion.div>
                  )}

                  {tab === "soundboard" && (
                    <motion.div
                      key="srv-soundboard"
                      className="p3-form-stack"
                      initial={{ opacity: 0, y: 8 }}
                      animate={{ opacity: 1, y: 0, transition: { duration: 0.18, ease: EASE_FLUID } }}
                      exit={{ opacity: 0, y: -6, transition: { duration: 0.1 } }}
                    >
                      <div className="settings-card" style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 12, flexWrap: "wrap" }}>
                        <div>
                          <div style={{ fontWeight: 700, fontSize: 14 }}>Soundboard ({guildSounds.length})</div>
                          <div style={{ fontSize: 12, color: "var(--text-muted)" }}>
                            Upload Ogg, MP3, or WAV clips. Playable globally across any voice channel.
                          </div>
                        </div>
                        {canManageExpr && onUpsertSoundboard && (
                          <div style={{ display: "flex", gap: 8, alignItems: "center", flexWrap: "wrap" }}>
                            <input
                              className="field-input"
                              style={{ width: 52, textAlign: "center" }}
                              placeholder="🔊"
                              value={newSbEmoji}
                              onChange={(e) => setNewSbEmoji(e.target.value)}
                            />
                            <input
                              className="field-input"
                              style={{ width: 135 }}
                              placeholder="Sound name"
                              value={newSbName}
                              onChange={(e) => setNewSbName(e.target.value)}
                            />
                            <label style={{ display: "flex", alignItems: "center", gap: 6, fontSize: 12, color: "var(--text-secondary)" }}>
                              <span>{newSbVol}%</span>
                              <input
                                type="range"
                                min={10}
                                max={200}
                                step={5}
                                value={newSbVol}
                                onChange={(e) => setNewSbVol(Number(e.target.value))}
                                style={{ width: 70, accentColor: "var(--brand)" }}
                              />
                            </label>
                            <button
                              className="btn-brand"
                              style={{ display: "inline-flex", alignItems: "center", gap: 6 }}
                              onClick={async () => {
                                const picked = await apiPickFiles(false, "audio");
                                if (!picked[0]) return;
                                const f = picked[0];
                                const base = newSbName.trim() || f.filename.replace(/\.[^.]+$/, "");
                                await onUpsertSoundboard(
                                  null,
                                  base,
                                  newSbEmoji.trim() || "🔊",
                                  f.hash,
                                  f.mime || "audio/wav",
                                  1000,
                                  newSbVol
                                );
                                setNewSbName("");
                                onToast(`Uploaded sound "${base}"`);
                              }}
                            >
                              <Upload size={14} /> Upload Sound
                            </button>
                          </div>
                        )}
                      </div>

                      {guildSounds.length === 0 ? (
                        <div style={{ color: "var(--text-muted)", fontSize: 13, padding: 12 }}>
                          No soundboard clips uploaded to this server yet.
                        </div>
                      ) : (
                        <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
                          {guildSounds.map((sc) => (
                            <div key={sc.id} className="p4-expr-row">
                              <div className="p4-expr-thumb" style={{ fontSize: 20 }}>
                                {sc.emoji}
                              </div>
                              <div style={{ flex: 1, minWidth: 0 }}>
                                <div style={{ fontWeight: 600, fontSize: 13.5 }}>{sc.name}</div>
                                <div style={{ fontSize: 11.5, color: "var(--text-muted)" }}>
                                  {(sc.duration_ms / 1000).toFixed(1)}s · {sc.volume_pct}% · {sc.mime}
                                </div>
                              </div>
                              <button
                                className="btn-secondary"
                                style={{ display: "inline-flex", alignItems: "center", gap: 5, padding: "5px 9px", fontSize: 12 }}
                                onClick={() => onPlaySoundboard?.(sc.id)}
                              >
                                <Play size={12} /> Play
                              </button>
                              {canManageExpr && onDeleteSoundboard && (
                                <button
                                  className="btn-danger"
                                  style={{ padding: "5px 8px" }}
                                  onClick={() => void onDeleteSoundboard(sc.id)}
                                  title="Delete Sound"
                                >
                                  <Trash2 size={14} />
                                </button>
                              )}
                            </div>
                          ))}
                        </div>
                      )}
                    </motion.div>
                  )}
                </AnimatePresence>
              </div>
            </section>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
};

// Keep icon import used cleanly
export { UserPlus };
