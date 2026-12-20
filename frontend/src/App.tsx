import React, { useCallback, useEffect, useMemo, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import {
  apiBootstrap,
  apiCreateChannel,
  apiCreateSpace,
  apiSendMessage,
  apiSpaceSnapshot,
  apiToggleReaction,
  apiUpdateConfig,
  apiUpdateProfile,
} from "./lib/bridge";
import { EASE_FLUID, TRANSITION_DRAWER, TRANSITION_EXIT } from "./lib/motion";
import {
  isBaseTheme,
  type AppConfig,
  type BootstrapState,
  type Channel,
  type ChannelKind,
  type ContextMenuItem,
  type ContextMenuState,
  type PresenceStatus,
  type SpaceSnapshot,
  type ThemeId,
  type UserProfile,
} from "./lib/types";
import { TitleBar } from "./components/TitleBar";
import { ServerRail } from "./components/ServerRail";
import { ChannelSidebar } from "./components/ChannelSidebar";
import { UserVoiceDock } from "./components/UserVoiceDock";
import { MainChat } from "./components/MainChat";
import { DmProfilePanel, MemberList } from "./components/MemberList";
import { FriendsView } from "./components/FriendsView";
import { ProfilePopout } from "./components/ProfilePopout";
import { ContextMenu } from "./components/ContextMenu";
import { SettingsModal } from "./components/SettingsModal";

export const App: React.FC = () => {
  const [boot, setBoot] = useState<BootstrapState | null>(null);
  const [snapshots, setSnapshots] = useState<Record<string, SpaceSnapshot>>({});
  const [activeView, setActiveView] = useState<"home" | "guild">("guild");
  const [activeSpaceId, setActiveSpaceId] = useState<string | null>(null);
  const [activeChannelId, setActiveChannelId] = useState<string | null>(null);
  const [activeHomeTab, setActiveHomeTab] = useState<"friends" | "dm">("friends");
  const [activeDmId, setActiveDmId] = useState<string | null>(null);

  const [activeTheme, setActiveTheme] = useState<ThemeId>("dark");
  const [compactMode, setCompactMode] = useState(false);
  const [showMemberList, setShowMemberList] = useState(true);

  const [muted, setMuted] = useState(false);
  const [deafened, setDeafened] = useState(false);
  const [activeVoice, setActiveVoice] = useState<{ spaceId: string; channelId: string; name: string; spaceName: string } | null>(null);
  const [cameraOn, setCameraOn] = useState(false);
  const [sharing, setSharing] = useState(false);
  const [rnnoise, setRnnoise] = useState(true);

  const [popoutOpen, setPopoutOpen] = useState(false);
  const [settingsTab, setSettingsTab] = useState<string | null>(null);
  const [contextMenu, setContextMenu] = useState<ContextMenuState | null>(null);
  const [createGuildOpen, setCreateGuildOpen] = useState(false);
  const [newGuildName, setNewGuildName] = useState("");
  const [createChannelKind, setCreateChannelKind] = useState<ChannelKind | null>(null);
  const [newChannelName, setNewChannelName] = useState("");
  const [toast, setToast] = useState<string | null>(null);

  const showToast = useCallback((msg: string) => {
    setToast(msg);
    window.setTimeout(() => {
      setToast((curr) => (curr === msg ? null : curr));
    }, 2600);
  }, []);

  useEffect(() => {
    if (isBaseTheme(activeTheme)) {
      document.documentElement.setAttribute("data-theme", activeTheme);
      document.documentElement.removeAttribute("data-color-theme");
    } else {
      document.documentElement.setAttribute("data-theme", "dark");
      document.documentElement.setAttribute("data-color-theme", activeTheme);
    }
  }, [activeTheme]);

  const loadSnapshot = useCallback(async (spaceId: string) => {
    const snap = await apiSpaceSnapshot(spaceId);
    setSnapshots((prev) => ({ ...prev, [spaceId]: snap }));
    return snap;
  }, []);

  useEffect(() => {
    void (async () => {
      const data = await apiBootstrap();
      setBoot(data);
      setRnnoise(data.config.audio.rnnoise_enabled);
      const firstGuild = data.spaces.find((s) => !s.is_dm);
      if (firstGuild) {
        setActiveSpaceId(firstGuild.id);
        setActiveView("guild");
        const snap = await apiSpaceSnapshot(firstGuild.id);
        setSnapshots({ [firstGuild.id]: snap });
        const firstText = snap.channels.find((c) => c.kind === "Text");
        if (firstText) setActiveChannelId(firstText.id);
      } else {
        setActiveView("home");
      }
    })();
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setSettingsTab(null);
        setPopoutOpen(false);
        setContextMenu(null);
        setCreateGuildOpen(false);
        setCreateChannelKind(null);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const handleSelectSpace = async (spaceId: string) => {
    setActiveView("guild");
    setActiveSpaceId(spaceId);
    const snap = snapshots[spaceId] ?? (await loadSnapshot(spaceId));
    const firstText = snap.channels.find((c) => c.kind === "Text");
    setActiveChannelId(firstText?.id ?? null);
  };

  const handleSelectDm = async (dmId: string) => {
    setActiveView("home");
    setActiveHomeTab("dm");
    setActiveDmId(dmId);
    if (!snapshots[dmId]) {
      await loadSnapshot(dmId);
    }
  };

  const handleSelectChannel = (ch: Channel) => {
    if (ch.kind === "Voice") {
      const spName = boot?.spaces.find((s) => s.id === ch.space_id)?.name ?? "Guild";
      setActiveVoice({
        spaceId: ch.space_id,
        channelId: ch.id,
        name: ch.name,
        spaceName: spName,
      });
      showToast(`Joined voice: ${ch.name} (${boot?.config.audio.opus_bitrate_kbps ?? 384} kbps Opus)`);
    } else {
      setActiveChannelId(ch.id);
    }
  };

  const handleContextMenu = (e: React.MouseEvent, items: ContextMenuItem[]) => {
    e.preventDefault();
    e.stopPropagation();
    setContextMenu({ x: e.clientX, y: e.clientY, items });
  };

  const dmSpaces = useMemo(
    () => (boot?.spaces ?? []).filter((s) => s.is_dm),
    [boot]
  );

  const currentSpaceId =
    activeView === "guild"
      ? activeSpaceId
      : activeHomeTab === "dm"
      ? activeDmId
      : null;

  const currentSpace = currentSpaceId
    ? boot?.spaces.find((s) => s.id === currentSpaceId) ?? null
    : null;
  const currentSnap = currentSpaceId ? snapshots[currentSpaceId] : undefined;
  const currentChannel =
    activeView === "home" && activeHomeTab === "dm"
      ? currentSnap?.channels[0] ?? null
      : currentSnap?.channels.find((c) => c.id === activeChannelId) ?? null;

  const handleSendMessage = async (content: string, replyTo: string | null) => {
    if (!currentSpaceId || !currentChannel) return;
    await apiSendMessage(currentSpaceId, currentChannel.id, content, replyTo);
    await loadSnapshot(currentSpaceId);
  };

  const handleToggleReaction = async (
    messageId: string,
    emoji: string,
    isSuper: boolean
  ) => {
    if (!currentSpaceId) return;
    await apiToggleReaction(currentSpaceId, messageId, emoji, isSuper);
    await loadSnapshot(currentSpaceId);
  };

  const handleSaveProfile = async (next: UserProfile) => {
    const saved = await apiUpdateProfile(next);
    setBoot((prev) =>
      prev
        ? {
            ...prev,
            profile: saved,
            profiles: { ...prev.profiles, [saved.user_id]: saved },
          }
        : prev
    );
  };

  const handleSetPresence = (status: PresenceStatus) => {
    if (!boot) return;
    void handleSaveProfile({ ...boot.profile, presence: status });
  };

  const handleSaveConfig = async (cfg: AppConfig) => {
    const saved = await apiUpdateConfig(cfg);
    setBoot((prev) => (prev ? { ...prev, config: saved } : prev));
  };

  const handleCreateGuild = async () => {
    if (!newGuildName.trim()) return;
    const sp = await apiCreateSpace(newGuildName, "Serverless P2P Guild");
    setNewGuildName("");
    setCreateGuildOpen(false);
    setBoot((prev) => (prev ? { ...prev, spaces: [...prev.spaces, sp] } : prev));
    await handleSelectSpace(sp.id);
    showToast(`Created guild "${sp.name}"`);
  };

  const handleCreateChannel = async () => {
    if (!activeSpaceId || !createChannelKind || !newChannelName.trim()) return;
    const ch = await apiCreateChannel(
      activeSpaceId,
      newChannelName.toLowerCase().replace(/\s+/g, "-"),
      createChannelKind,
      null
    );
    setNewChannelName("");
    setCreateChannelKind(null);
    await loadSnapshot(activeSpaceId);
    if (ch.kind !== "Voice") setActiveChannelId(ch.id);
    showToast(`Created ${ch.kind} channel #${ch.name}`);
  };

  if (!boot) {
    return (
      <div
        style={{
          width: "100%",
          height: "100%",
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          color: "var(--text-muted)",
          background: "var(--bg-rail)",
        }}
      >
        Loading ChudCord local vault…
      </div>
    );
  }

  const dmPeerProfile =
    currentSpace?.is_dm && currentSpace.dm_peer_id
      ? boot.profiles[currentSpace.dm_peer_id] ?? null
      : null;

  const titleLabel =
    activeView === "home"
      ? activeHomeTab === "dm"
        ? "Direct Messages"
        : "Friends"
      : currentSpace?.name ?? "ChudCord";

  return (
    <div className="app-shell">
      <TitleBar
        title={titleLabel}
        isHome={activeView === "home"}
        onBack={() => setActiveView("home")}
        onForward={() => {
          const g = boot.spaces.find((s) => !s.is_dm);
          if (g) void handleSelectSpace(g.id);
        }}
        onOpenSettings={() => setSettingsTab("keybinds")}
        onToast={showToast}
      />

      <div className="workspace-row">
        <ServerRail
          spaces={boot.spaces}
          folders={boot.folders}
          activeView={activeView}
          activeSpaceId={activeSpaceId}
          onSelectHome={() => {
            setActiveView("home");
            setActiveHomeTab("friends");
          }}
          onSelectSpace={(id) => void handleSelectSpace(id)}
          onOpenCreateGuild={() => setCreateGuildOpen(true)}
          onContextMenu={handleContextMenu}
          onToast={showToast}
        />

        <div className="content-frame">
          <ChannelSidebar
            mode={activeView}
            activeSpace={currentSpace}
            channels={currentSnap?.channels ?? []}
            dmSpaces={dmSpaces}
            profiles={boot.profiles}
            activeChannelId={activeChannelId}
            activeHomeTab={activeHomeTab}
            activeDmId={activeDmId}
            activeVoiceChannelId={activeVoice?.channelId ?? null}
            localProfile={boot.profile}
            onSelectChannel={handleSelectChannel}
            onSelectFriends={() => setActiveHomeTab("friends")}
            onSelectDm={(id) => void handleSelectDm(id)}
            onOpenCreateChannel={(kind) => setCreateChannelKind(kind)}
            onOpenSettings={(t) => setSettingsTab(t ?? "appearance")}
            onContextMenu={handleContextMenu}
            onToast={showToast}
          />

          <AnimatePresence mode="wait">
            {activeView === "home" && activeHomeTab === "friends" ? (
              <motion.div
                key="friends-view"
                style={{ flex: 1, minWidth: 0, display: "flex" }}
                initial={{ opacity: 0, y: 8 }}
                animate={{ opacity: 1, y: 0, transition: { duration: 0.2, ease: EASE_FLUID } }}
                exit={{ opacity: 0, y: -4, transition: { duration: 0.12 } }}
              >
                <FriendsView
                  profiles={boot.profiles}
                  localUserId={boot.user_id}
                  onStartDm={(uid) => {
                    const dm = dmSpaces.find((s) => s.dm_peer_id === uid);
                    if (dm) void handleSelectDm(dm.id);
                    else showToast("Direct message handshake lands in Phase 3!");
                  }}
                  onToast={showToast}
                />
              </motion.div>
            ) : (
              <motion.div
                key="chat-view"
                style={{ flex: 1, minWidth: 0, display: "flex" }}
                initial={{ opacity: 0, y: 8 }}
                animate={{ opacity: 1, y: 0, transition: { duration: 0.2, ease: EASE_FLUID } }}
                exit={{ opacity: 0, y: -4, transition: { duration: 0.12 } }}
              >
                <MainChat
                  spaceId={currentSpaceId ?? ""}
                  channel={currentChannel}
                  messages={
                    currentChannel
                      ? currentSnap?.messages[currentChannel.id] ?? []
                      : []
                  }
                  pinnedMessages={
                    currentChannel
                      ? currentSnap?.pinned_messages[currentChannel.id] ?? []
                      : []
                  }
                  members={currentSnap?.members ?? []}
                  roles={currentSnap?.roles ?? []}
                  profiles={boot.profiles}
                  localUserId={boot.user_id}
                  showMemberList={showMemberList}
                  compactMode={compactMode}
                  isDm={!!currentSpace?.is_dm}
                  dmAvatarSeed={dmPeerProfile?.user_id}
                  onToggleMemberList={() => setShowMemberList((v) => !v)}
                  onSendMessage={handleSendMessage}
                  onToggleReaction={handleToggleReaction}
                  onContextMenu={handleContextMenu}
                  onToast={showToast}
                />

                <AnimatePresence initial={false}>
                  {showMemberList && (
                    <motion.div
                      key={dmPeerProfile ? "dm-drawer" : "member-drawer"}
                      initial={{ width: 0, opacity: 0 }}
                      animate={{ width: dmPeerProfile ? 300 : 240, opacity: 1, transition: TRANSITION_DRAWER }}
                      exit={{ width: 0, opacity: 0, transition: TRANSITION_EXIT }}
                      style={{ overflow: "hidden", display: "flex", flexShrink: 0 }}
                    >
                      {dmPeerProfile ? (
                        <DmProfilePanel
                          profile={dmPeerProfile}
                          onOpenFullProfile={() => setSettingsTab("profile")}
                        />
                      ) : (
                        <MemberList
                          members={currentSnap?.members ?? []}
                          roles={currentSnap?.roles ?? []}
                          profiles={boot.profiles}
                          onContextMenu={handleContextMenu}
                          onToast={showToast}
                        />
                      )}
                    </motion.div>
                  )}
                </AnimatePresence>
              </motion.div>
            )}
          </AnimatePresence>
        </div>

        {/* Floating Bottom-Left User + Active Voice Dock */}
        <UserVoiceDock
          profile={boot.profile}
          muted={muted}
          deafened={deafened}
          voiceChannelName={activeVoice?.name ?? null}
          voiceSpaceName={activeVoice?.spaceName ?? null}
          cameraOn={cameraOn}
          sharing={sharing}
          rnnoise={rnnoise}
          opusBitrateKbps={boot.config.audio.opus_bitrate_kbps}
          onToggleMute={() => setMuted((m) => !m)}
          onToggleDeafen={() => {
            setDeafened((d) => {
              const next = !d;
              if (next) setMuted(true);
              return next;
            });
          }}
          onDisconnectVoice={() => {
            setActiveVoice(null);
            setCameraOn(false);
            setSharing(false);
            showToast("Disconnected from voice");
          }}
          onToggleCamera={() => {
            setCameraOn((c) => !c);
            showToast("Webcam video mesh activates in Phase 5");
          }}
          onToggleShare={() => {
            setSharing((s) => !s);
            showToast("4K60 DXGI screen share activates in Phase 5");
          }}
          onToggleRnnoise={() => setRnnoise((r) => !r)}
          onOpenPopout={() => setPopoutOpen((v) => !v)}
          onOpenSettings={() => setSettingsTab("appearance")}
          onToast={showToast}
        />
      </div>

      <AnimatePresence>
        {popoutOpen && (
          <ProfilePopout
            profile={boot.profile}
            onClose={() => setPopoutOpen(false)}
            onEditProfile={() => setSettingsTab("profile")}
            onSetPresence={handleSetPresence}
            onToast={showToast}
          />
        )}
      </AnimatePresence>

      <AnimatePresence>
        {settingsTab && (
          <SettingsModal
            initialTab={settingsTab}
            userId={boot.user_id}
            deviceId={boot.device_id}
            profile={boot.profile}
            config={boot.config}
            spaces={boot.spaces}
            activeTheme={activeTheme}
            compactMode={compactMode}
            onClose={() => setSettingsTab(null)}
            onChangeTheme={(t) => setActiveTheme(t)}
            onToggleCompact={() => setCompactMode((v) => !v)}
            onSaveProfile={handleSaveProfile}
            onSaveConfig={handleSaveConfig}
            onToast={showToast}
          />
        )}
      </AnimatePresence>

      <AnimatePresence>
        {createGuildOpen && (
          <motion.div
            key="create-guild-bg"
            className="modal-backdrop"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1, transition: { duration: 0.18 } }}
            exit={{ opacity: 0, transition: TRANSITION_EXIT }}
            onClick={() => setCreateGuildOpen(false)}
          >
            <motion.div
              className="small-modal"
              initial={{ opacity: 0, scale: 0.95, y: 10 }}
              animate={{ opacity: 1, scale: 1, y: 0, transition: { duration: 0.2, ease: EASE_FLUID } }}
              exit={{ opacity: 0, scale: 0.96, y: 8, transition: TRANSITION_EXIT }}
              onClick={(e) => e.stopPropagation()}
            >
              <h2 style={{ margin: 0, fontSize: 19 }}>Create a Serverless Guild</h2>
              <div style={{ fontSize: 13, color: "var(--text-secondary)" }}>
                Signed locally with your Ed25519 keypair and synced peer-to-peer over Iroh QUIC.
              </div>
              <input
                className="field-input"
                placeholder="Guild name"
                value={newGuildName}
                onChange={(e) => setNewGuildName(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") void handleCreateGuild();
                }}
                autoFocus
              />
              <div style={{ display: "flex", justifyContent: "flex-end", gap: 8 }}>
                <button className="btn-secondary" onClick={() => setCreateGuildOpen(false)}>Cancel</button>
                <button className="btn-brand" onClick={() => void handleCreateGuild()}>Create</button>
              </div>
            </motion.div>
          </motion.div>
        )}
      </AnimatePresence>

      <AnimatePresence>
        {createChannelKind && (
          <motion.div
            key="create-ch-bg"
            className="modal-backdrop"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1, transition: { duration: 0.18 } }}
            exit={{ opacity: 0, transition: TRANSITION_EXIT }}
            onClick={() => setCreateChannelKind(null)}
          >
            <motion.div
              className="small-modal"
              initial={{ opacity: 0, scale: 0.95, y: 10 }}
              animate={{ opacity: 1, scale: 1, y: 0, transition: { duration: 0.2, ease: EASE_FLUID } }}
              exit={{ opacity: 0, scale: 0.96, y: 8, transition: TRANSITION_EXIT }}
              onClick={(e) => e.stopPropagation()}
            >
              <h2 style={{ margin: 0, fontSize: 19 }}>Create {createChannelKind} Channel</h2>
              <input
                className="field-input"
                placeholder="new-channel"
                value={newChannelName}
                onChange={(e) => setNewChannelName(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") void handleCreateChannel();
                }}
                autoFocus
              />
              <div style={{ display: "flex", justifyContent: "flex-end", gap: 8 }}>
                <button className="btn-secondary" onClick={() => setCreateChannelKind(null)}>Cancel</button>
                <button className="btn-brand" onClick={() => void handleCreateChannel()}>Create</button>
              </div>
            </motion.div>
          </motion.div>
        )}
      </AnimatePresence>

      <ContextMenu menu={contextMenu} onClose={() => setContextMenu(null)} />

      <AnimatePresence>
        {toast && (
          <motion.div
            key={toast}
            className="toast"
            initial={{ opacity: 0, x: "-50%", y: -12, scale: 0.96 }}
            animate={{ opacity: 1, x: "-50%", y: 0, scale: 1, transition: { duration: 0.22, ease: EASE_FLUID } }}
            exit={{ opacity: 0, x: "-50%", y: -8, scale: 0.97, transition: TRANSITION_EXIT }}
          >
            {toast}
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
};
