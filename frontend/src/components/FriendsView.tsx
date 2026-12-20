import React, { useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import { MessageCircle, MoreVertical, Search, Users, Volume2 } from "lucide-react";
import { displayNameClass } from "../lib/customization";
import { EASE_FLUID, SPRING_GLIDE } from "../lib/motion";
import { Avatar } from "./Avatar";
import type { UserProfile } from "../lib/types";

interface FriendsViewProps {
  profiles: Record<string, UserProfile>;
  localUserId: string;
  onStartDm: (userId: string) => void;
  onToast: (msg: string) => void;
}

export const FriendsView: React.FC<FriendsViewProps> = ({
  profiles,
  localUserId,
  onStartDm,
  onToast,
}) => {
  const [tab, setTab] = useState<"online" | "all">("online");
  const [search, setSearch] = useState("");
  const others = Object.values(profiles).filter((p) => p.user_id !== localUserId);
  const filtered = others.filter((p) => {
    if (tab === "online" && (p.presence === "Offline" || p.presence === "Invisible")) return false;
    const q = search.trim().toLowerCase();
    if (!q) return true;
    return (
      p.display_name.toLowerCase().includes(q) || p.handle.toLowerCase().includes(q)
    );
  });

  return (
    <div className="main-pane">
      <div className="friends-toolbar">
        <div style={{ display: "flex", alignItems: "center", gap: 8, fontWeight: 700, paddingRight: 8, borderRight: "1px solid var(--border-strong)" }}>
          <Users size={18} color="var(--text-muted)" />
          <span>Friends</span>
        </div>
        {(["online", "all"] as const).map((t) => (
          <button
            key={t}
            className={`friends-tab${tab === t ? " active" : ""}`}
            style={{ position: "relative" }}
            onClick={() => setTab(t)}
          >
            {tab === t && (
              <motion.span
                layoutId="friends-tab-bg"
                className="friends-tab-pill"
                transition={SPRING_GLIDE}
              />
            )}
            <span style={{ position: "relative", zIndex: 1 }}>
              {t === "online" ? "Online" : "All"}
            </span>
          </button>
        ))}
        <button
          className="btn-brand"
          style={{ marginLeft: 4 }}
          onClick={() => onToast("Paste a chudcord://user/... ticket to add a friend (Phase 3)")}
        >
          Add Friend
        </button>
      </div>

      <div className="main-body-row">
        <div className="friends-list-pane">
          <div className="friends-search">
            <Search size={15} color="var(--text-muted)" />
            <input
              placeholder="Search"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
            />
          </div>

          <AnimatePresence mode="wait">
            <motion.div
              key={tab}
              initial={{ opacity: 0, y: 8 }}
              animate={{ opacity: 1, y: 0, transition: { duration: 0.19, ease: EASE_FLUID } }}
              exit={{ opacity: 0, y: -6, transition: { duration: 0.12 } }}
            >
              <div className="role-group-label" style={{ paddingLeft: 2, marginBottom: 4 }}>
                {tab === "online" ? `Online — ${filtered.length}` : `All Friends — ${filtered.length}`}
              </div>

              <div>
                {filtered.map((p) => (
                  <div key={p.user_id} className="friend-row">
                    <div style={{ display: "flex", alignItems: "center", gap: 12, minWidth: 0 }}>
                      <Avatar
                        name={p.display_name}
                        seed={p.user_id}
                        blobHash={p.avatar_blob}
                        size={36}
                        status={p.presence}
                        borderColor="var(--bg-chat)"
                        decoration={p.avatar_decoration}
                      />
                      <div style={{ minWidth: 0 }}>
                        <div style={{ display: "flex", alignItems: "center", gap: 6, fontWeight: 600 }}>
                          <span className={displayNameClass(p.display_name_style)}>
                            {p.display_name}
                          </span>
                          {p.guild_tag && <span className="guild-tag-pill">{p.guild_tag}</span>}
                        </div>
                        <div style={{ fontSize: 12, color: "var(--text-muted)" }}>
                          {p.activity ||
                            p.custom_status_text ||
                            (p.presence === "DoNotDisturb" ? "Do Not Disturb" : p.presence)}
                        </div>
                      </div>
                    </div>
                    <div style={{ display: "flex", gap: 8 }}>
                      <button
                        className="friend-action-circle"
                        title="Message"
                        onClick={() => onStartDm(p.user_id)}
                      >
                        <MessageCircle size={16} />
                      </button>
                      <button
                        className="friend-action-circle"
                        title="More"
                        onClick={() => onToast(`Options for ${p.display_name}`)}
                      >
                        <MoreVertical size={16} />
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            </motion.div>
          </AnimatePresence>
        </div>

        <aside className="active-now-panel">
          <div style={{ fontSize: 17, fontWeight: 800 }}>Active Now</div>
          <div className="active-now-card">
            <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
              <Avatar name="Fynn" seed="ed25519-fynn" size={32} status="Online" borderColor="var(--bg-card)" />
              <div>
                <div style={{ fontWeight: 700, fontSize: 13.5 }}>Dinonugget Gang</div>
                <div style={{ fontSize: 12, color: "var(--text-muted)", display: "flex", alignItems: "center", gap: 4 }}>
                  <Volume2 size={12} /> In a Voice Channel · 384 kbps
                </div>
              </div>
            </div>
            <div style={{ fontSize: 12, color: "var(--text-secondary)", padding: "6px 8px", borderRadius: 6, background: "var(--bg-card-inner)" }}>
              Lounge #1
            </div>
          </div>

          <div className="active-now-card">
            <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
              <Avatar name="snazzymacaroni" seed="ed25519-snazzy" size={32} status="Idle" borderColor="var(--bg-card)" />
              <div>
                <div style={{ fontWeight: 700, fontSize: 13.5 }}>snazzymacaroni</div>
                <div style={{ fontSize: 12, color: "var(--text-muted)" }}>Crosshair X — 13h</div>
              </div>
            </div>
          </div>
        </aside>
      </div>
    </div>
  );
};
