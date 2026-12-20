import React from "react";
import { motion } from "motion/react";
import { Award, Check, Copy, Pencil, Users } from "lucide-react";
import { blobUrl } from "../lib/bridge";
import {
  displayNameClass,
  profileEffectClass,
  profileFrameClass,
} from "../lib/customization";
import { EASE_FLUID, TRANSITION_EXIT } from "../lib/motion";
import { Avatar } from "./Avatar";
import type { PresenceStatus, UserProfile } from "../lib/types";

interface ProfilePopoutProps {
  profile: UserProfile;
  blobRevisions?: Record<string, number>;
  onClose: () => void;
  onEditProfile: () => void;
  onSetPresence: (status: PresenceStatus) => void;
  onToast: (msg: string) => void;
}

const STATUSES: { value: PresenceStatus; label: string; color: string }[] = [
  { value: "Online", label: "Online", color: "var(--green)" },
  { value: "Idle", label: "Idle", color: "var(--yellow)" },
  { value: "DoNotDisturb", label: "Do Not Disturb", color: "var(--red)" },
  { value: "Invisible", label: "Invisible", color: "#80848e" },
];

export const ProfilePopout: React.FC<ProfilePopoutProps> = ({
  profile,
  blobRevisions,
  onClose,
  onEditProfile,
  onSetPresence,
  onToast,
}) => {
  const effectCls = profileEffectClass(profile.profile_effect);
  const bannerUrl = blobUrl(profile.banner_blob, profile.banner_blob ? blobRevisions?.[profile.banner_blob] : undefined);
  return (
    <>
      <motion.div
        key="popout-scrim"
        style={{ position: "fixed", inset: 0, zIndex: 55 }}
        initial={{ opacity: 0 }}
        animate={{ opacity: 1, transition: { duration: 0.16 } }}
        exit={{ opacity: 0, transition: { duration: 0.14 } }}
        onClick={onClose}
      />
      <motion.div
        key="popout-card"
        className={`profile-popout ${profileFrameClass(profile.profile_frame)}`}
        style={{
          backgroundImage: `linear-gradient(180deg, ${profile.accent_primary}28, ${profile.accent_secondary}14 60%, var(--bg-floating))`,
          transformOrigin: "bottom left",
        }}
        initial={{ opacity: 0, scale: 0.94, y: 12 }}
        animate={{ opacity: 1, scale: 1, y: 0, transition: { duration: 0.22, ease: EASE_FLUID } }}
        exit={{ opacity: 0, scale: 0.95, y: 10, transition: TRANSITION_EXIT }}
        onClick={(e) => e.stopPropagation()}
      >
        {effectCls && <span className={effectCls} aria-hidden="true" />}
        <div
          className="popout-banner"
          style={{ background: profile.banner_color || "var(--brand)", overflow: "hidden" }}
        >
          {bannerUrl && (
            <img src={bannerUrl} alt="Profile banner" style={{ width: "100%", height: "100%", objectFit: "cover" }} />
          )}
        </div>
        <div className="popout-avatar-row">
          <Avatar
            name={profile.display_name}
            seed={profile.user_id}
            blobHash={profile.avatar_blob}
            blobRev={profile.avatar_blob ? blobRevisions?.[profile.avatar_blob] : undefined}
            size={76}
            status={profile.presence}
            borderColor="var(--bg-floating)"
            decoration={profile.avatar_decoration}
          />
          {profile.custom_status_text && (
            <div className="thought-bubble">“{profile.custom_status_text}”</div>
          )}
        </div>

        <div className="popout-content">
          <div>
            <div style={{ fontSize: 19, fontWeight: 800, display: "flex", alignItems: "center", gap: 6 }}>
              <span className={displayNameClass(profile.display_name_style)}>
                {profile.display_name}
              </span>
            </div>
            <div style={{ fontSize: 12.5, color: "var(--text-secondary)", display: "flex", alignItems: "center", gap: 6, marginTop: 2 }}>
              <span>{profile.handle}</span>
              {profile.pronouns && <span>· {profile.pronouns}</span>}
              {profile.guild_tag && <span className="guild-tag-pill">{profile.guild_tag}</span>}
            </div>
          </div>

          <div className="badges-pill">
            <span>⚔️</span>
            <span>🎮</span>
            <span>🖥️</span>
            <span>⚡</span>
            <span>🛡️</span>
            <span style={{ color: "var(--text-muted)", fontWeight: 700 }}>+1</span>
          </div>

          {profile.bio && (
            <div style={{ fontSize: 12.5, color: "var(--text-secondary)", lineHeight: 1.4, whiteSpace: "pre-wrap" }}>
              {profile.bio.slice(0, 120)}
              {profile.bio.length > 120 ? "…" : ""}
            </div>
          )}

          <div className="profile-card-section" style={{ flexDirection: "row", alignItems: "center", justifyContent: "space-between" }}>
            <span style={{ fontSize: 12, fontWeight: 700 }}>Game Collection</span>
            <div style={{ display: "flex", gap: 4 }}>
              <span style={{ width: 22, height: 22, borderRadius: 4, background: "#eab308", display: "inline-flex", alignItems: "center", justifyContent: "center", fontSize: 9, fontWeight: 800, color: "#000" }}>BT</span>
              <span style={{ width: 22, height: 22, borderRadius: 4, background: "#16a34a", display: "inline-flex", alignItems: "center", justifyContent: "center", fontSize: 9, fontWeight: 800, color: "#fff" }}>MC</span>
              <span style={{ width: 22, height: 22, borderRadius: 4, background: "#ef4444", display: "inline-flex", alignItems: "center", justifyContent: "center", fontSize: 9, fontWeight: 800, color: "#fff" }}>VL</span>
            </div>
          </div>

          <div className="menu-group">
            <button className="menu-item" onClick={() => { onClose(); onEditProfile(); }}>
              <Pencil size={14} /> Edit Profile
            </button>
            <div className="context-sep" />
            {STATUSES.map((s) => (
              <button
                key={s.value}
                className="menu-item"
                onClick={() => onSetPresence(s.value)}
              >
                <span style={{ width: 10, height: 10, borderRadius: "50%", background: s.color }} />
                <span style={{ flex: 1 }}>{s.label}</span>
                {profile.presence === s.value && <Check size={14} />}
              </button>
            ))}
            <div className="context-sep" />
            <button className="menu-item" onClick={() => onToast("Profile badges")}>
              <Award size={14} /> Badges
            </button>
          </div>

          <div className="menu-group">
            <button className="menu-item" onClick={() => onToast("Ed25519 identity switch arrives in Phase 6")}>
              <Users size={14} /> Switch Accounts
            </button>
            <button
              className="menu-item"
              onClick={() => {
                navigator.clipboard?.writeText(profile.user_id);
                onToast("Copied Ed25519 User ID!");
                onClose();
              }}
            >
              <Copy size={14} /> Copy User ID
            </button>
          </div>
        </div>
      </motion.div>
    </>
  );
};
