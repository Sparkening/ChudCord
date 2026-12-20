import React, { useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import { Compass, MessageSquare, Plus } from "lucide-react";
import { avatarColor, blobUrl, initials, rgbHex } from "../lib/bridge";
import { EASE_FLUID, SPRING_GLIDE, TRANSITION_EXIT } from "../lib/motion";
import type { ContextMenuItem, ServerFolder, Space } from "../lib/types";

interface ServerRailProps {
  spaces: Space[];
  folders: ServerFolder[];
  activeView: "home" | "guild";
  activeSpaceId: string | null;
  blobRevisions?: Record<string, number>;
  onSelectHome: () => void;
  onSelectSpace: (spaceId: string) => void;
  onOpenCreateGuild: () => void;
  onOpenJoinInvite: () => void;
  onOpenInviteModal: (space: Space) => void;
  onOpenServerSettings: (spaceId: string) => void;
  onLeaveSpace: (space: Space) => void;
  onContextMenu: (e: React.MouseEvent, items: ContextMenuItem[]) => void;
  onToast: (msg: string) => void;
}

export const ServerRail: React.FC<ServerRailProps> = ({
  spaces,
  folders,
  activeView,
  activeSpaceId,
  blobRevisions,
  onSelectHome,
  onSelectSpace,
  onOpenCreateGuild,
  onOpenJoinInvite,
  onOpenInviteModal,
  onOpenServerSettings,
  onLeaveSpace,
  onContextMenu,
  onToast,
}) => {
  const [expandedFolders, setExpandedFolders] = useState<Record<string, boolean>>({});
  const [tooltip, setTooltip] = useState<{ label: string; top: number } | null>(null);
  const guilds = spaces.filter((s) => !s.is_dm);
  const folderedIds = new Set(folders.flatMap((f) => f.space_ids));
  const standaloneGuilds = guilds.filter((g) => !folderedIds.has(g.id));

  const showTip = (e: React.MouseEvent<HTMLElement>, label: string) => {
    const r = e.currentTarget.getBoundingClientRect();
    setTooltip({ label, top: r.top + r.height / 2 });
  };
  const hideTip = () => setTooltip(null);

  const renderGuildIcon = (sp: Space) => {
    const isActive = activeView === "guild" && activeSpaceId === sp.id;
    const hasUnread = (sp.unread ?? 0) > 0;
    const imgUrl = blobUrl(sp.icon_blob, sp.icon_blob ? blobRevisions?.[sp.icon_blob] : undefined);
    return (
      <div
        key={sp.id}
        className={`rail-item-wrap${isActive ? " active" : ""}${hasUnread ? " unread" : ""}`}
        onContextMenu={(e) =>
          onContextMenu(e, [
            { label: `Mark ${sp.name} Read`, onClick: () => onToast(`Marked ${sp.name} as read`) },
            {
              label: "Invite People",
              onClick: () => onOpenInviteModal(sp),
            },
            {
              label: "Server Settings",
              separatorBefore: true,
              onClick: () => onOpenServerSettings(sp.id),
            },
            { label: "Notification Settings", onClick: () => onToast("All notifications enabled") },
            { label: "Leave Server", danger: true, separatorBefore: true, onClick: () => onLeaveSpace(sp) },
          ])
        }
      >
        {isActive ? (
          <motion.span
            layoutId="rail-active-pill"
            className="rail-pill rail-pill-active"
            transition={SPRING_GLIDE}
          />
        ) : (
          <span className="rail-pill" />
        )}
        <button
          className={`rail-icon${imgUrl ? " guild-img" : ""}`}
          aria-label={sp.name}
          onMouseEnter={(e) => showTip(e, sp.name)}
          onMouseLeave={hideTip}
          onClick={() => onSelectSpace(sp.id)}
          style={!isActive && !imgUrl && sp.accent ? { background: "var(--bg-elevated)" } : undefined}
        >
          {imgUrl ? (
            <img src={imgUrl} alt={sp.name} style={{ width: "100%", height: "100%", objectFit: "cover" }} />
          ) : (
            initials(sp.name)
          )}
          {hasUnread && <span className="rail-icon-badge">{sp.unread}</span>}
        </button>
      </div>
    );
  };

  return (
    <nav className="server-rail" aria-label="Servers">
      <div className={`rail-item-wrap${activeView === "home" ? " active" : ""}`}>
        {activeView === "home" ? (
          <motion.span
            layoutId="rail-active-pill"
            className="rail-pill rail-pill-active"
            transition={SPRING_GLIDE}
          />
        ) : (
          <span className="rail-pill" />
        )}
        <button
          className={`rail-icon${activeView === "home" ? " home-active" : ""}`}
          aria-label="Direct Messages & Friends"
          onMouseEnter={(e) => showTip(e, "Direct Messages")}
          onMouseLeave={hideTip}
          onClick={onSelectHome}
        >
          <MessageSquare size={22} fill={activeView === "home" ? "currentColor" : "none"} />
        </button>
      </div>

      <span className="rail-divider" />

      {standaloneGuilds.map(renderGuildIcon)}

      {folders.map((folder) => {
        const members = guilds.filter((g) => folder.space_ids.includes(g.id));
        if (members.length === 0) return null;
        const expanded = !!expandedFolders[folder.id];
        const totalUnread = members.reduce((sum, m) => sum + (m.unread ?? 0), 0);
        const tint = rgbHex(folder.color_rgb);
        return (
          <motion.div
            key={folder.id}
            layout
            transition={SPRING_GLIDE}
            className={`rail-folder${expanded ? " expanded" : " collapsed"}`}
            style={{
              background: expanded ? `${tint}24` : `${tint}2e`,
              border: expanded ? `1px solid ${tint}42` : "1px solid transparent",
              position: "relative",
            }}
          >
            {expanded ? (
              <>
                <button
                  aria-label={`Collapse ${folder.name}`}
                  onMouseEnter={(e) => showTip(e, `Collapse ${folder.name}`)}
                  onMouseLeave={hideTip}
                  onClick={() => setExpandedFolders((p) => ({ ...p, [folder.id]: false }))}
                  style={{
                    color: tint,
                    fontSize: 10,
                    fontWeight: 800,
                    letterSpacing: "0.04em",
                    padding: "2px 0",
                    width: "100%",
                  }}
                >
                  {folder.name.slice(0, 3).toUpperCase()}
                </button>
                <AnimatePresence initial={false}>
                  <motion.div
                    initial={{ opacity: 0, height: 0 }}
                    animate={{ opacity: 1, height: "auto", transition: { duration: 0.22, ease: EASE_FLUID } }}
                    exit={{ opacity: 0, height: 0, transition: TRANSITION_EXIT }}
                    style={{ display: "flex", flexDirection: "column", alignItems: "center", gap: 6, width: "100%", overflow: "hidden" }}
                  >
                    {members.map(renderGuildIcon)}
                  </motion.div>
                </AnimatePresence>
              </>
            ) : (
              <div className={`rail-item-wrap${totalUnread > 0 ? " unread" : ""}`}>
                <span className="rail-pill" />
                <button
                  aria-label={`${folder.name} (${members.length} servers)`}
                  onMouseEnter={(e) => showTip(e, folder.name)}
                  onMouseLeave={hideTip}
                  onClick={() => setExpandedFolders((p) => ({ ...p, [folder.id]: true }))}
                  style={{ width: 48, height: 48, display: "flex", alignItems: "center", justifyContent: "center", position: "relative" }}
                >
                  <div className="rail-folder-grid">
                    {members.slice(0, 4).map((m) => (
                      <span
                        key={m.id}
                        className="rail-folder-mini"
                        style={{ background: m.accent ?? avatarColor(m.name) }}
                      >
                        {initials(m.name).slice(0, 1)}
                      </span>
                    ))}
                  </div>
                  {totalUnread > 0 && <span className="rail-icon-badge">{totalUnread}</span>}
                </button>
              </div>
            )}
          </motion.div>
        );
      })}

      <span className="rail-divider" />

      <div className="rail-item-wrap">
        <button
          className="rail-icon action"
          aria-label="Add or Join a Server"
          onMouseEnter={(e) => showTip(e, "Add a Server")}
          onMouseLeave={hideTip}
          onClick={onOpenCreateGuild}
        >
          <Plus size={22} />
        </button>
      </div>

      <div className="rail-item-wrap">
        <button
          className="rail-icon action"
          aria-label="Join via Invite Ticket"
          onMouseEnter={(e) => showTip(e, "Join via Invite")}
          onMouseLeave={hideTip}
          onClick={onOpenJoinInvite}
        >
          <Compass size={20} />
        </button>
      </div>

      <AnimatePresence>
        {tooltip && (
          <motion.div
            key={tooltip.label}
            className="rail-tooltip"
            style={{ top: tooltip.top }}
            initial={{ opacity: 0, x: -6, y: "-50%" }}
            animate={{ opacity: 1, x: 0, y: "-50%", transition: { duration: 0.14, ease: EASE_FLUID } }}
            exit={{ opacity: 0, x: -4, y: "-50%", transition: { duration: 0.1 } }}
          >
            {tooltip.label}
          </motion.div>
        )}
      </AnimatePresence>
    </nav>
  );
};
