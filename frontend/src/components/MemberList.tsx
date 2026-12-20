import React, { useMemo } from "react";
import { blobUrl, rgbHex } from "../lib/bridge";
import {
  displayNameClass,
  profileEffectClass,
  profileFrameClass,
} from "../lib/customization";
import { Avatar } from "./Avatar";
import {
  PERMISSIONS,
  hasPermission,
  type ContextMenuItem,
  type GuildRole,
  type Member,
  type UserProfile,
} from "../lib/types";

interface MemberListProps {
  members: Member[];
  roles: GuildRole[];
  profiles: Record<string, UserProfile>;
  blobRevisions?: Record<string, number>;
  localUserId: string;
  myPermissions: number;
  ownerId?: string;
  onMessageMember: (userId: string) => void;
  onManageRoles: () => void;
  onKickMember: (userId: string, name: string) => void;
  onContextMenu: (e: React.MouseEvent, items: ContextMenuItem[]) => void;
  onToast: (msg: string) => void;
}

export const MemberList: React.FC<MemberListProps> = ({
  members,
  roles,
  profiles,
  blobRevisions,
  localUserId,
  myPermissions,
  ownerId,
  onMessageMember,
  onManageRoles,
  onKickMember,
  onContextMenu,
  onToast,
}) => {
  const canManageRoles = hasPermission(myPermissions, PERMISSIONS.MANAGE_ROLES);
  const canKick = hasPermission(myPermissions, PERMISSIONS.KICK_MEMBERS);
  const groups = useMemo(() => {
    const hoistedRoles = [...roles]
      .filter((r) => r.hoisted)
      .sort((a, b) => b.position - a.position);
    const assigned = new Set<string>();
    const out: { label: string; color?: string; members: Member[]; offline?: boolean }[] = [];

    const isOffline = (m: Member) => {
      const st = profiles[m.user_id]?.presence ?? "Online";
      return st === "Offline" || st === "Invisible";
    };

    for (const r of hoistedRoles) {
      const list = members.filter(
        (m) => !isOffline(m) && !assigned.has(m.user_id) && m.custom_role_ids.includes(r.id)
      );
      if (list.length > 0) {
        list.forEach((m) => assigned.add(m.user_id));
        out.push({
          label: `${r.name} — ${list.length}`,
          color: r.color_rgb > 0 ? rgbHex(r.color_rgb) : undefined,
          members: list,
        });
      }
    }

    const onlineRest = members.filter((m) => !isOffline(m) && !assigned.has(m.user_id));
    if (onlineRest.length > 0) {
      out.push({ label: `Online — ${onlineRest.length}`, members: onlineRest });
    }

    const offline = members.filter((m) => isOffline(m));
    if (offline.length > 0) {
      out.push({ label: `Offline — ${offline.length}`, members: offline, offline: true });
    }

    return out;
  }, [members, roles, profiles]);

  return (
    <aside className="member-list" aria-label="Members">
      {groups.map((grp) => (
        <div key={grp.label}>
          <div className="role-group-label">{grp.label}</div>
          {grp.members.map((m) => {
            const p = profiles[m.user_id];
            const name = m.nickname || p?.display_name || m.user_id.slice(0, 8);
            const sub =
              p?.activity ||
              (p?.custom_status_text ? `${p.custom_status_emoji} ${p.custom_status_text}`.trim() : "");
            const dnCls = displayNameClass(p?.display_name_style);
            return (
              <button
                key={m.user_id}
                className={`member-row${grp.offline ? " offline" : ""}`}
                onClick={() => onToast(`${name} — Ed25519 peer`)}
                onContextMenu={(e) => {
                  const items: ContextMenuItem[] = [];
                  if (m.user_id !== localUserId) {
                    items.push({ label: `Message ${name}`, onClick: () => onMessageMember(m.user_id) });
                  }
                  items.push({
                    label: "Copy User ID",
                    onClick: () => {
                      navigator.clipboard?.writeText(m.user_id);
                      onToast("Copied User ID");
                    },
                  });
                  if (canManageRoles) {
                    items.push({ label: "Manage Roles", separatorBefore: true, onClick: onManageRoles });
                  }
                  if (canKick && m.user_id !== localUserId && m.user_id !== ownerId) {
                    items.push({ label: "Kick Member", danger: true, onClick: () => onKickMember(m.user_id, name) });
                  }
                  onContextMenu(e, items);
                }}
              >
                <Avatar
                  name={name}
                  seed={m.user_id}
                  blobHash={m.space_avatar_blob ?? p?.avatar_blob}
                  blobRev={(m.space_avatar_blob ?? p?.avatar_blob) ? blobRevisions?.[(m.space_avatar_blob ?? p?.avatar_blob)!] : undefined}
                  size={32}
                  status={p?.presence ?? "Online"}
                  borderColor="var(--bg-members)"
                  decoration={m.space_avatar_decoration ?? p?.avatar_decoration}
                />
                <div className="member-meta">
                  <span
                    className={`member-name ${dnCls}`}
                    style={!dnCls ? { color: grp.color ?? "var(--text-primary)" } : undefined}
                  >
                    {name}
                  </span>
                  {sub && <span className="member-activity">{sub}</span>}
                </div>
              </button>
            );
          })}
        </div>
      ))}
    </aside>
  );
};

interface DmProfilePanelProps {
  profile: UserProfile;
  blobRevisions?: Record<string, number>;
  onOpenFullProfile: () => void;
}

export const DmProfilePanel: React.FC<DmProfilePanelProps> = ({
  profile,
  blobRevisions,
  onOpenFullProfile,
}) => {
  const effectCls = profileEffectClass(profile.profile_effect);
  const bannerUrl = blobUrl(profile.banner_blob, profile.banner_blob ? blobRevisions?.[profile.banner_blob] : undefined);
  return (
    <aside
      className={`dm-profile-panel ${profileFrameClass(profile.profile_frame)}`}
      style={{
        position: "relative",
        backgroundImage: `linear-gradient(180deg, ${profile.accent_primary}1f, ${profile.accent_secondary}12 65%, transparent)`,
      }}
    >
      {effectCls && <span className={effectCls} aria-hidden="true" />}
      <div
        className="dm-profile-banner"
        style={{ background: profile.banner_color || "var(--brand)", overflow: "hidden" }}
      >
        {bannerUrl && (
          <img src={bannerUrl} alt="Banner" style={{ width: "100%", height: "100%", objectFit: "cover" }} />
        )}
      </div>
      <div className="dm-profile-body">
        <div style={{ marginTop: -38 }}>
          <Avatar
            name={profile.display_name}
            seed={profile.user_id}
            blobHash={profile.avatar_blob}
            blobRev={profile.avatar_blob ? blobRevisions?.[profile.avatar_blob] : undefined}
            size={74}
            status={profile.presence}
            borderColor="var(--bg-members)"
            decoration={profile.avatar_decoration}
          />
        </div>
        <div>
          <div style={{ fontSize: 19, fontWeight: 800 }}>
            <span className={displayNameClass(profile.display_name_style)}>
              {profile.display_name}
            </span>
          </div>
          <div style={{ fontSize: 13, color: "var(--text-secondary)", display: "flex", alignItems: "center", gap: 6, marginTop: 2 }}>
            <span>{profile.handle}</span>
            {profile.guild_tag && <span className="guild-tag-pill">{profile.guild_tag}</span>}
          </div>
          <div className="badges-pill" style={{ marginTop: 8 }}>
            <span>⚔️</span>
            <span>🎮</span>
            <span>🖥️</span>
            <span>⚡</span>
            <span style={{ color: "var(--text-muted)", fontWeight: 700 }}>+1</span>
          </div>
        </div>

        <div className="profile-card-section">
          <span className="section-kicker">About Me</span>
          <div style={{ fontSize: 12.5, color: "var(--text-secondary)", lineHeight: 1.45, whiteSpace: "pre-wrap" }}>
            {profile.bio || "Serverless ChudCord peer."}
          </div>
          <span className="section-kicker" style={{ marginTop: 6 }}>Member Since</span>
          <div style={{ fontSize: 12.5, color: "var(--text-secondary)" }}>29 Mar 2018</div>
        </div>

        <div className="profile-card-section">
          <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
            <span className="section-kicker">Game Collection</span>
            <span style={{ fontSize: 11, color: "var(--text-muted)" }}>2 games</span>
          </div>
          <div style={{ display: "flex", gap: 6 }}>
            <div style={{ width: 42, height: 52, borderRadius: 6, background: "#2563eb", display: "flex", alignItems: "center", justifyContent: "center", fontSize: 9, fontWeight: 800, color: "#fff" }}>HYT</div>
            <div style={{ width: 42, height: 52, borderRadius: 6, background: "#16a34a", display: "flex", alignItems: "center", justifyContent: "center", fontSize: 9, fontWeight: 800, color: "#fff" }}>MC</div>
          </div>
        </div>

        <button className="btn-secondary" style={{ width: "100%" }} onClick={onOpenFullProfile}>
          View Full Profile
        </button>
      </div>
    </aside>
  );
};
