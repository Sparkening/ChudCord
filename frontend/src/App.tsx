import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import {
  apiAddFriendByTicket,
  apiBootstrap,
  apiCancelBlobDownload,
  apiCheckBlobsLocal,
  apiCreateChannel,
  apiCreateGroupDm,
  apiCreatePoll,
  apiCreateSpace,
  apiCreateThread,
  apiDeleteChannel,
  apiDeleteCustomEmoji,
  apiDeleteCustomSticker,
  apiDeleteGuildRole,
  apiDeleteMessage,
  apiDeleteSoundboardClip,
  apiEditMessage,
  apiGenerateFriendTicket,
  apiGenerateInviteTicket,
  apiIngestFilePaths,
  apiJoinSpaceByTicket,
  apiJoinVoiceChannel,
  apiKickMember,
  apiLeaveSpace,
  apiLeaveVoiceChannel,
  apiPauseBlobDownload,
  apiPlaySoundboardClip,
  apiSaveClip,
  apiSendMessage,
  apiSendTyping,
  apiSetMemberGuildRoles,
  apiSetPeerMuted,
  apiSetPeerVolume,
  apiSetPttPressed,
  apiSetRnnoise,
  apiSetVoiceDeafen,
  apiSetVoiceMute,
  apiSpaceSnapshot,
  apiStartBlobDownload,
  apiStartCamera,
  apiStartDmWithUser,
  apiStartScreenShare,
  apiStopCamera,
  apiStopScreenShare,
  apiTogglePinMessage,
  apiToggleReaction,
  apiUpdateChannel,
  apiUpdateConfig,
  apiUpdateProfile,
  apiUpdateSpace,
  apiUpdateSpaceMemberProfile,
  apiUpsertCustomEmoji,
  apiUpsertCustomSticker,
  apiUpsertGuildRole,
  apiUpsertSoundboardClip,
  apiVotePoll,
  apiWatchStream,
  isTauri,
  subscribeToBackendEvents,
} from "./lib/bridge";
import { EASE_FLUID, TRANSITION_DRAWER, TRANSITION_EXIT } from "./lib/motion";
import {
  PERMISSIONS,
  isBaseTheme,
  type ActiveVoiceSession,
  type AppConfig,
  type AttachmentRef,
  type BlobProgressEvent,
  type BootstrapState,
  type Channel,
  type ChannelKind,
  type ContextMenuItem,
  type ContextMenuState,
  type PollOption,
  type PresenceStatus,
  type SavedClipInfo,
  type SoundboardPlayedEvent,
  type Space,
  type SpaceMemberProfile,
  type SpaceSnapshot,
  type StagedAttachment,
  type ThemeId,
  type TypingPeerState,
  type UserProfile,
  type VoiceParticipant,
} from "./lib/types";
import { TitleBar } from "./components/TitleBar";
import { ServerRail } from "./components/ServerRail";
import { ChannelSidebar } from "./components/ChannelSidebar";
import { UserVoiceDock } from "./components/UserVoiceDock";
import { MainChat } from "./components/MainChat";
import { VoiceStageView } from "./components/VoiceStageView";
import { DmProfilePanel, MemberList } from "./components/MemberList";
import { FriendsView } from "./components/FriendsView";
import { ProfilePopout } from "./components/ProfilePopout";
import { ContextMenu } from "./components/ContextMenu";
import { SettingsModal } from "./components/SettingsModal";
import { ImageRemixModal } from "./components/ImageRemixModal";
import {
  ClipSavedModal,
  ScreenSharePickerModal,
  SoundboardPopover,
} from "./components/Phase5Modals";
import {
  ChannelEditorModal,
  CreateJoinServerModal,
  CreatePollModal,
  DmConnectModal,
  InviteModal,
  ServerSettingsModal,
  type ServerSettingsTab,
} from "./components/Phase3Modals";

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
  const [voiceSession, setVoiceSession] = useState<ActiveVoiceSession | null>(null);
  const [voiceParticipants, setVoiceParticipants] = useState<VoiceParticipant[]>([]);
  const [speakingUserIds, setSpeakingUserIds] = useState<string[]>([]);
  const [micLevelDb, setMicLevelDb] = useState<number>(-90);
  const [relayViewerCount, setRelayViewerCount] = useState<number>(0);
  const [isRelayTreeActive, setIsRelayTreeActive] = useState<boolean>(false);
  const [voiceDeviceWarning, setVoiceDeviceWarning] = useState<string | null>(null);
  const [viewingVoiceChannelId, setViewingVoiceChannelId] = useState<string | null>(null);
  const [peerVolumes, setPeerVolumes] = useState<Record<string, number>>({});
  const [peerMuted, setPeerMuted] = useState<Record<string, boolean>>({});
  const [floatingSounds, setFloatingSounds] = useState<SoundboardPlayedEvent[]>([]);
  const [sharePickerOpen, setSharePickerOpen] = useState(false);
  const [soundboardOpen, setSoundboardOpen] = useState(false);
  const [savedClip, setSavedClip] = useState<SavedClipInfo | null>(null);
  const [cameraOn, setCameraOn] = useState(false);
  const [sharing, setSharing] = useState(false);
  const [rnnoise, setRnnoise] = useState(true);

  const [popoutOpen, setPopoutOpen] = useState(false);
  const [settingsTab, setSettingsTab] = useState<string | null>(null);
  const [contextMenu, setContextMenu] = useState<ContextMenuState | null>(null);
  const [typingPeers, setTypingPeers] = useState<TypingPeerState[]>([]);

  // Phase 3 native modals
  const [cjModal, setCjModal] = useState<{ open: boolean; tab: "create" | "join" }>({ open: false, tab: "create" });
  const [inviteSpace, setInviteSpace] = useState<Space | null>(null);
  const [dmConnectModal, setDmConnectModal] = useState<{ open: boolean; tab: "group" | "friend" }>({ open: false, tab: "group" });
  const [channelModal, setChannelModal] = useState<{ open: boolean; kind: ChannelKind; editing: Channel | null }>({ open: false, kind: "Text", editing: null });
  const [pollModalOpen, setPollModalOpen] = useState(false);
  const [serverSettings, setServerSettings] = useState<{ open: boolean; spaceId: string | null; tab: ServerSettingsTab }>({ open: false, spaceId: null, tab: "overview" });

  // Phase 4 state: blobs, resumable transfers, staged uploads, Remix & drag-drop
  const [blobRevisions, setBlobRevisions] = useState<Record<string, number>>({});
  const [blobTransfers, setBlobTransfers] = useState<Record<string, BlobProgressEvent>>({});
  const [localBlobs, setLocalBlobs] = useState<Record<string, boolean>>({});
  const [stagedAttachments, setStagedAttachments] = useState<StagedAttachment[]>([]);
  const [remixTarget, setRemixTarget] = useState<{ open: boolean; src: string | null; filename: string }>({ open: false, src: null, filename: "remix.png" });
  const [isDragHover, setIsDragHover] = useState(false);
  const previewTimersRef = useRef<Record<string, number>>({});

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

  // Real-time Rust -> React push event subscriptions (zero polling!)
  useEffect(() => {
    return subscribeToBackendEvents({
      onNodeOnline: ({ endpoint_id }) => {
        setBoot((prev) => (prev ? { ...prev, endpoint_id } : prev));
      },
      onSpaceSynced: (payload) => {
        setBoot((prev) =>
          prev
            ? {
                ...prev,
                spaces: payload.spaces,
                profiles: { ...prev.profiles, ...payload.profiles },
                custom_emojis: payload.custom_emojis ?? prev.custom_emojis,
                custom_stickers: payload.custom_stickers ?? prev.custom_stickers,
                soundboard_clips: payload.soundboard_clips ?? prev.soundboard_clips,
              }
            : prev
        );
        setSnapshots((prev) => ({ ...prev, [payload.space_id]: payload.snapshot }));
      },
      onDmReceived: (payload) => {
        setBoot((prev) =>
          prev
            ? {
                ...prev,
                spaces: payload.spaces,
                profiles: { ...prev.profiles, ...payload.profiles },
                custom_emojis: payload.custom_emojis ?? prev.custom_emojis,
                custom_stickers: payload.custom_stickers ?? prev.custom_stickers,
                soundboard_clips: payload.soundboard_clips ?? prev.soundboard_clips,
              }
            : prev
        );
        setSnapshots((prev) => ({ ...prev, [payload.space_id]: payload.snapshot }));
        const incoming = payload.spaces.find((s) => s.id === payload.space_id);
        if (incoming) showToast(`New encrypted conversation: ${incoming.name}`);
      },
      onVoiceState: (vs) => {
        setVoiceSession(vs.session);
        setVoiceParticipants(vs.participants);
        setSpeakingUserIds(vs.speaking_user_ids);
        setRelayViewerCount(vs.relay_viewer_count);
        setIsRelayTreeActive(vs.is_relay_tree_active);
        setVoiceDeviceWarning(vs.device_warning);
        if (vs.session) {
          setMuted(vs.session.muted);
          setDeafened(vs.session.deafened);
          setCameraOn(vs.session.camera_on);
          setSharing(vs.session.sharing_screen);
        }
      },
      onSpeaking: ({ speaking_user_ids }) => {
        setSpeakingUserIds(speaking_user_ids);
      },
      onAudioLevel: ({ mic_db }) => {
        setMicLevelDb(mic_db);
      },
      onSoundboardPlayed: (ev) => {
        setFloatingSounds((prev) => [...prev.slice(-3), ev]);
        window.setTimeout(() => {
          setFloatingSounds((prev) => prev.filter((item) => item !== ev));
        }, 3200);
      },
      onBlobFetched: ({ hash }) => {
        setLocalBlobs((prev) => ({ ...prev, [hash]: true }));
        setBlobRevisions((prev) => ({ ...prev, [hash]: (prev[hash] ?? 0) + 1 }));
      },
      onBlobProgress: (ev) => {
        setBlobTransfers((prev) => ({ ...prev, [ev.hash]: ev }));
        if (ev.state === "Completed") {
          setLocalBlobs((prev) => ({ ...prev, [ev.hash]: true }));
          setBlobRevisions((prev) => ({ ...prev, [ev.hash]: (prev[ev.hash] ?? 0) + 1 }));
        }
      },
      onFilesDragHover: (hovering) => {
        setIsDragHover(hovering);
      },
      onFilesDropped: (paths) => {
        setIsDragHover(false);
        void apiIngestFilePaths(paths)
          .then((items) => {
            if (items.length > 0) {
              setStagedAttachments((prev) => [...prev, ...items]);
              showToast(`Staged ${items.length} file${items.length === 1 ? "" : "s"} for P2P upload`);
            }
          })
          .catch((e) => showToast(String(e)));
      },
      onTyping: (payload) => {
        const expires = Date.now() + 4500;
        setTypingPeers((prev) => {
          const rest = prev.filter(
            (t) => !(t.channel_id === payload.channel_id && t.user_id === payload.user_id)
          );
          return [...rest, { ...payload, expires_at_ms: expires }];
        });
      },
      onPresence: ({ user_id, presence }) => {
        setBoot((prev) => {
          if (!prev) return prev;
          const existing = prev.profiles[user_id];
          return {
            ...prev,
            live_presences: { ...(prev.live_presences ?? {}), [user_id]: presence },
            profiles: existing
              ? { ...prev.profiles, [user_id]: { ...existing, presence } }
              : prev.profiles,
          };
        });
      },
      onPeerError: ({ context, error }) => {
        showToast(`${context}: ${error}`);
      },
    });
  }, [showToast]);

  // Prune expired typing indicators cleanly
  useEffect(() => {
    if (typingPeers.length === 0) return;
    const id = window.setInterval(() => {
      const now = Date.now();
      setTypingPeers((prev) => prev.filter((t) => t.expires_at_ms > now));
    }, 800);
    return () => window.clearInterval(id);
  }, [typingPeers.length]);

  const handleSaveClip = useCallback(async (trimStartMs?: number, trimEndMs?: number) => {
    try {
      const clip = await apiSaveClip(trimStartMs, trimEndMs);
      setSavedClip(clip);
      showToast(`Saved clip: ${clip.filename}`);
    } catch (e) {
      showToast(String(e));
    }
  }, [showToast]);

  const handlePlaySoundboard = useCallback(async (clipIdOrPreset: string) => {
    try {
      const ev = await apiPlaySoundboardClip(clipIdOrPreset, false, !activeVoice);
      if (ev) {
        setFloatingSounds((prev) => [...prev.slice(-3), ev]);
        window.setTimeout(() => {
          setFloatingSounds((prev) => prev.filter((item) => item !== ev));
        }, 3200);
      } else {
        showToast("Previewed sound locally");
      }
    } catch (e) {
      showToast(String(e));
    }
  }, [activeVoice, showToast]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setSettingsTab(null);
        setPopoutOpen(false);
        setContextMenu(null);
        setCjModal((p) => ({ ...p, open: false }));
        setInviteSpace(null);
        setDmConnectModal((p) => ({ ...p, open: false }));
        setChannelModal((p) => ({ ...p, open: false }));
        setPollModalOpen(false);
        setServerSettings((p) => ({ ...p, open: false }));
        setRemixTarget((p) => ({ ...p, open: false }));
        setSharePickerOpen(false);
        setSoundboardOpen(false);
        setSavedClip(null);
      } else if (e.altKey && (e.key === "c" || e.key === "C")) {
        e.preventDefault();
        void handleSaveClip();
      } else if (boot?.config.audio.push_to_talk && e.code === "Backquote") {
        void apiSetPttPressed(true);
      }
    };
    const onKeyUp = (e: KeyboardEvent) => {
      if (boot?.config.audio.push_to_talk && e.code === "Backquote") {
        void apiSetPttPressed(false);
      }
    };
    window.addEventListener("keydown", onKey);
    window.addEventListener("keyup", onKeyUp);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("keyup", onKeyUp);
    };
  }, [boot?.config.audio.push_to_talk, handleSaveClip]);

  const handleSelectSpace = async (spaceId: string) => {
    setActiveView("guild");
    setActiveSpaceId(spaceId);
    setViewingVoiceChannelId(null);
    const snap = snapshots[spaceId] ?? (await loadSnapshot(spaceId));
    const firstText = snap.channels.find((c) => c.kind === "Text");
    setActiveChannelId(firstText?.id ?? null);
  };

  const handleSelectDm = async (dmId: string) => {
    setActiveView("home");
    setActiveHomeTab("dm");
    setActiveDmId(dmId);
    setViewingVoiceChannelId(null);
    if (!snapshots[dmId]) {
      await loadSnapshot(dmId);
    }
  };

  const handleJoinVoice = async (ch: Channel) => {
    const spName = boot?.spaces.find((s) => s.id === ch.space_id)?.name ?? "Guild";
    setActiveVoice({
      spaceId: ch.space_id,
      channelId: ch.id,
      name: ch.name,
      spaceName: spName,
    });
    setViewingVoiceChannelId(ch.id);
    try {
      const vs = await apiJoinVoiceChannel(ch.space_id, ch.id);
      setVoiceSession(vs.session);
      setVoiceParticipants(vs.participants);
      setSpeakingUserIds(vs.speaking_user_ids);
      setRelayViewerCount(vs.relay_viewer_count);
      setIsRelayTreeActive(vs.is_relay_tree_active);
      setVoiceDeviceWarning(vs.device_warning);
      showToast(`Joined voice: ${ch.name} (${ch.bitrate_kbps || boot?.config.audio.opus_bitrate_kbps || 384} kbps Opus)`);
    } catch (e) {
      showToast(String(e));
    }
  };

  const handleDisconnectVoice = async () => {
    await apiLeaveVoiceChannel();
    setActiveVoice(null);
    setVoiceSession(null);
    setVoiceParticipants([]);
    setSpeakingUserIds([]);
    setCameraOn(false);
    setSharing(false);
    setViewingVoiceChannelId(null);
    setSoundboardOpen(false);
    showToast("Disconnected from voice");
  };

  const handleSelectChannel = (ch: Channel) => {
    if (ch.kind === "Voice" || ch.kind === "Stage") {
      setViewingVoiceChannelId(ch.id);
      if (activeVoice?.channelId !== ch.id) {
        void handleJoinVoice(ch);
      }
    } else {
      setViewingVoiceChannelId(null);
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
  const currentPermissions =
    currentSnap?.my_permissions ??
    (currentSpace?.is_dm
      ? PERMISSIONS.DEFAULT_MEMBER_PERMISSIONS | PERMISSIONS.MANAGE_MESSAGES
      : PERMISSIONS.ADMINISTRATOR);
  const currentChannel =
    activeView === "home" && activeHomeTab === "dm"
      ? currentSnap?.channels.find((c) => c.kind === "Text") ?? currentSnap?.channels[0] ?? null
      : currentSnap?.channels.find((c) => c.id === activeChannelId) ?? null;

  const activeChannelTyping = useMemo(
    () =>
      currentChannel
        ? typingPeers.filter((t) => t.channel_id === currentChannel.id)
        : [],
    [typingPeers, currentChannel]
  );

  const handleSendMessage = async (
    content: string,
    replyTo: string | null,
    attachments?: AttachmentRef[]
  ) => {
    if (!currentSpaceId || !currentChannel) return;
    await apiSendMessage(currentSpaceId, currentChannel.id, content, replyTo, attachments);
    if (attachments) {
      setLocalBlobs((prev) => {
        const next = { ...prev };
        for (const a of attachments) next[a.hash] = true;
        return next;
      });
    }
    await loadSnapshot(currentSpaceId);
  };

  const handleStartDownload = (spaceId: string, att: AttachmentRef) => {
    if (isTauri()) {
      void apiStartBlobDownload(spaceId, att.hash, att.filename, att.size_bytes).catch((e) =>
        showToast(String(e))
      );
      return;
    }
    // Browser preview (!isTauri()) simulated resumable chunked download for UI QA
    if (previewTimersRef.current[att.hash]) return;
    const total = att.size_bytes || 100 * 1024 * 1024;
    const existing = blobTransfers[att.hash];
    let done = existing && existing.state === "Paused" ? existing.bytes_transferred : 0;
    const step = Math.max(total / 25, 1024 * 1024);
    const totalChunks = Math.max(1, Math.ceil(total / (256 * 1024)));
    setBlobTransfers((prev) => ({
      ...prev,
      [att.hash]: {
        hash: att.hash,
        space_id: spaceId,
        filename: att.filename,
        bytes_transferred: done,
        total_bytes: total,
        speed_bps: Math.round(step * 5),
        completed_chunks: Math.floor((done / total) * totalChunks),
        total_chunks: totalChunks,
        state: "InProgress",
        error: null,
      },
    }));
    previewTimersRef.current[att.hash] = window.setInterval(() => {
      done = Math.min(total, done + step);
      const finished = done >= total;
      setBlobTransfers((prev) => ({
        ...prev,
        [att.hash]: {
          hash: att.hash,
          space_id: spaceId,
          filename: att.filename,
          bytes_transferred: done,
          total_bytes: total,
          speed_bps: finished ? 0 : Math.round(step * 5),
          completed_chunks: Math.floor((done / total) * totalChunks),
          total_chunks: totalChunks,
          state: finished ? "Completed" : "InProgress",
          error: null,
        },
      }));
      if (finished) {
        window.clearInterval(previewTimersRef.current[att.hash]);
        delete previewTimersRef.current[att.hash];
        setLocalBlobs((prev) => ({ ...prev, [att.hash]: true }));
        showToast(`Verified & saved ${att.filename} (BLAKE3)`);
      }
    }, 200);
  };

  const handlePauseDownload = (hash: string) => {
    if (isTauri()) {
      void apiPauseBlobDownload(hash);
      return;
    }
    const id = previewTimersRef.current[hash];
    if (id) {
      window.clearInterval(id);
      delete previewTimersRef.current[hash];
    }
    setBlobTransfers((prev) => {
      const curr = prev[hash];
      return curr ? { ...prev, [hash]: { ...curr, state: "Paused", speed_bps: 0 } } : prev;
    });
  };

  const handleCancelDownload = (hash: string) => {
    if (isTauri()) {
      void apiCancelBlobDownload(hash);
      return;
    }
    const id = previewTimersRef.current[hash];
    if (id) {
      window.clearInterval(id);
      delete previewTimersRef.current[hash];
    }
    setBlobTransfers((prev) => {
      const next = { ...prev };
      delete next[hash];
      return next;
    });
  };

  // Query local availability of message attachments when active snapshot changes
  useEffect(() => {
    if (!currentSnap || !isTauri()) return;
    const hashes: string[] = [];
    for (const msgs of Object.values(currentSnap.messages)) {
      for (const m of msgs) {
        for (const a of m.attachments ?? []) {
          if (a.hash && !localBlobs[a.hash] && !hashes.includes(a.hash)) {
            hashes.push(a.hash);
          }
        }
      }
    }
    if (hashes.length === 0) return;
    void apiCheckBlobsLocal(hashes).then((res) => {
      setLocalBlobs((prev) => ({ ...prev, ...res }));
    });
  }, [currentSnap, localBlobs]);

  const handleEditMessage = async (messageId: string, newContent: string) => {
    if (!currentSpaceId) return;
    await apiEditMessage(currentSpaceId, messageId, newContent);
    await loadSnapshot(currentSpaceId);
  };

  const handleDeleteMessage = async (messageId: string) => {
    if (!currentSpaceId) return;
    await apiDeleteMessage(currentSpaceId, messageId);
    await loadSnapshot(currentSpaceId);
    showToast("Message deleted");
  };

  const handleTogglePin = async (messageId: string, pinned: boolean) => {
    if (!currentSpaceId) return;
    await apiTogglePinMessage(currentSpaceId, messageId, pinned);
    await loadSnapshot(currentSpaceId);
    showToast(pinned ? "Message pinned" : "Message unpinned");
  };

  const handleCreateThread = async (starterMessageId: string | null, name: string) => {
    if (!currentSpaceId || !currentChannel) return;
    const th = await apiCreateThread(currentSpaceId, currentChannel.id, starterMessageId, name);
    await loadSnapshot(currentSpaceId);
    setActiveChannelId(th.id);
    showToast(`Created thread "${th.name}"`);
  };

  const handleCreatePoll = async (
    question: string,
    options: PollOption[],
    allowMultiselect: boolean,
    durationHours: number | null
  ) => {
    if (!currentSpaceId || !currentChannel) return;
    await apiCreatePoll(currentSpaceId, currentChannel.id, question, options, allowMultiselect, durationHours);
    await loadSnapshot(currentSpaceId);
    showToast("Poll posted!");
  };

  const handleVotePoll = async (pollId: string, optionIndices: number[]) => {
    if (!currentSpaceId) return;
    await apiVotePoll(currentSpaceId, pollId, optionIndices);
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

  const handleSaveSpaceMemberProfile = async (
    spaceId: string,
    mp: SpaceMemberProfile
  ) => {
    await apiUpdateSpaceMemberProfile(spaceId, mp);
    await loadSnapshot(spaceId);
  };

  const handleSetPresence = (status: PresenceStatus) => {
    if (!boot) return;
    void handleSaveProfile({ ...boot.profile, presence: status });
  };

  const handleSaveConfig = async (cfg: AppConfig) => {
    const saved = await apiUpdateConfig(cfg);
    setBoot((prev) => (prev ? { ...prev, config: saved } : prev));
  };

  const handleCreateGuild = async (
    name: string,
    description: string,
    vanitySlug: string | null
  ) => {
    const sp = await apiCreateSpace(name, description, vanitySlug);
    const data = await apiBootstrap();
    setBoot(data);
    await handleSelectSpace(sp.id);
    showToast(`Created server "${sp.name}"`);
  };

  const handleJoinGuild = async (ticket: string) => {
    const sp = await apiJoinSpaceByTicket(ticket);
    const data = await apiBootstrap();
    setBoot(data);
    await handleSelectSpace(sp.id);
    showToast(`Joined "${sp.name}" over P2P!`);
  };

  const handleLeaveSpace = async (space: Space) => {
    await apiLeaveSpace(space.id);
    const data = await apiBootstrap();
    setBoot(data);
    const nextGuild = data.spaces.find((s) => !s.is_dm);
    if (nextGuild) {
      await handleSelectSpace(nextGuild.id);
    } else {
      setActiveSpaceId(null);
      setActiveView("home");
      setActiveHomeTab("friends");
    }
    showToast(`Left "${space.name}"`);
  };

  const handleStartDm = async (targetUserId: string) => {
    try {
      const dm = await apiStartDmWithUser(targetUserId);
      const data = await apiBootstrap();
      setBoot(data);
      await handleSelectDm(dm.id);
    } catch (e) {
      showToast(e instanceof Error ? e.message : String(e));
    }
  };

  const handleCreateGroupDm = async (name: string, memberIds: string[]) => {
    const sp = await apiCreateGroupDm(name, memberIds);
    const data = await apiBootstrap();
    setBoot(data);
    await handleSelectDm(sp.id);
    showToast(`Created Group DM "${sp.name}"`);
  };

  const handleAddFriend = async (ticket: string) => {
    const dm = await apiAddFriendByTicket(ticket);
    const data = await apiBootstrap();
    setBoot(data);
    await handleSelectDm(dm.id);
    showToast(`Connected with ${dm.name}!`);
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
    currentSpace?.is_dm && !currentSpace.is_group_dm && currentSpace.dm_peer_id
      ? boot.profiles[currentSpace.dm_peer_id] ?? null
      : null;

  const titleLabel =
    activeView === "home"
      ? activeHomeTab === "dm"
        ? "Direct Messages"
        : "Friends"
      : currentSpace?.name ?? "ChudCord";

  const srvSettingsSpace = serverSettings.spaceId
    ? boot.spaces.find((s) => s.id === serverSettings.spaceId) ?? null
    : null;
  const srvSettingsSnap = serverSettings.spaceId
    ? snapshots[serverSettings.spaceId]
    : undefined;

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
          blobRevisions={blobRevisions}
          onSelectHome={() => {
            setActiveView("home");
            setActiveHomeTab("friends");
          }}
          onSelectSpace={(id) => void handleSelectSpace(id)}
          onOpenCreateGuild={() => setCjModal({ open: true, tab: "create" })}
          onOpenJoinInvite={() => setCjModal({ open: true, tab: "join" })}
          onOpenInviteModal={(sp) => setInviteSpace(sp)}
          onOpenServerSettings={(spaceId) => {
            void loadSnapshot(spaceId);
            setServerSettings({ open: true, spaceId, tab: "overview" });
          }}
          onLeaveSpace={(sp) => void handleLeaveSpace(sp)}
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
            voiceParticipants={voiceParticipants}
            speakingUserIds={speakingUserIds}
            localProfile={boot.profile}
            myPermissions={currentPermissions}
            blobRevisions={blobRevisions}
            onSelectChannel={handleSelectChannel}
            onSelectFriends={() => {
              setActiveHomeTab("friends");
              setViewingVoiceChannelId(null);
            }}
            onSelectDm={(id) => void handleSelectDm(id)}
            onOpenCreateChannel={(kind) => setChannelModal({ open: true, kind, editing: null })}
            onEditChannel={(ch) => setChannelModal({ open: true, kind: ch.kind, editing: ch })}
            onOpenInvite={() => currentSpace && setInviteSpace(currentSpace)}
            onOpenServerSettings={(tab) =>
              currentSpace &&
              setServerSettings({
                open: true,
                spaceId: currentSpace.id,
                tab: tab ?? "overview",
              })
            }
            onOpenDmConnect={(tab) => setDmConnectModal({ open: true, tab })}
            onOpenSettings={(t) => setSettingsTab(t ?? "appearance")}
            onSetPeerVolume={(uid, gain) => {
              setPeerVolumes((p) => ({ ...p, [uid]: gain }));
              void apiSetPeerVolume(uid, gain);
            }}
            onSetPeerMuted={(uid, m) => {
              setPeerMuted((p) => ({ ...p, [uid]: m }));
              void apiSetPeerMuted(uid, m);
            }}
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
                  onStartDm={(uid) => void handleStartDm(uid)}
                  onOpenAddFriend={() => setDmConnectModal({ open: true, tab: "friend" })}
                  onToast={showToast}
                />
              </motion.div>
            ) : viewingVoiceChannelId &&
              currentSnap?.channels.find((c) => c.id === viewingVoiceChannelId) ? (
              <motion.div
                key="voice-stage-view"
                style={{ flex: 1, minWidth: 0, display: "flex" }}
                initial={{ opacity: 0, y: 8 }}
                animate={{ opacity: 1, y: 0, transition: { duration: 0.2, ease: EASE_FLUID } }}
                exit={{ opacity: 0, y: -4, transition: { duration: 0.12 } }}
              >
                {(() => {
                  const vch = currentSnap.channels.find((c) => c.id === viewingVoiceChannelId)!;
                  return (
                    <VoiceStageView
                      channel={vch}
                      spaceName={currentSpace?.name ?? "Guild"}
                      session={voiceSession}
                      participants={voiceParticipants}
                      speakingUserIds={speakingUserIds}
                      profiles={boot.profiles}
                      blobRevisions={blobRevisions}
                      localUserId={boot.user_id}
                      opusBitrateKbps={boot.config.audio.opus_bitrate_kbps}
                      videoBgMode={boot.config.video.video_background || "none"}
                      relayViewerCount={relayViewerCount}
                      isRelayTreeActive={isRelayTreeActive}
                      deviceWarning={voiceDeviceWarning}
                      peerVolumes={peerVolumes}
                      peerMuted={peerMuted}
                      floatingSounds={floatingSounds}
                      onJoinVoice={() => void handleJoinVoice(vch)}
                      onDisconnect={() => void handleDisconnectVoice()}
                      onToggleMute={() => {
                        const next = !muted;
                        setMuted(next);
                        setVoiceSession((s) => (s ? { ...s, muted: next } : s));
                        setVoiceParticipants((prev) =>
                          prev.map((p) => (p.user_id === boot.user_id ? { ...p, muted: next } : p))
                        );
                        void apiSetVoiceMute(next);
                      }}
                      onToggleDeafen={() => {
                        const next = !deafened;
                        setDeafened(next);
                        if (next) setMuted(true);
                        setVoiceSession((s) =>
                          s ? { ...s, deafened: next, muted: next ? true : s.muted } : s
                        );
                        setVoiceParticipants((prev) =>
                          prev.map((p) =>
                            p.user_id === boot.user_id
                              ? { ...p, deafened: next, muted: next ? true : p.muted }
                              : p
                          )
                        );
                        void apiSetVoiceDeafen(next);
                      }}
                      onToggleCamera={async () => {
                        if (cameraOn) {
                          setCameraOn(false);
                          setVoiceSession((s) => (s ? { ...s, camera_on: false } : s));
                          setVoiceParticipants((prev) =>
                            prev.map((p) => (p.user_id === boot.user_id ? { ...p, camera_on: false } : p))
                          );
                          await apiStopCamera();
                        } else {
                          try {
                            await apiStartCamera(boot.config.video.preferred_camera_index ?? 0, false);
                            setCameraOn(true);
                            setVoiceSession((s) => (s ? { ...s, camera_on: true } : s));
                            setVoiceParticipants((prev) =>
                              prev.map((p) => (p.user_id === boot.user_id ? { ...p, camera_on: true } : p))
                            );
                          } catch (e) {
                            showToast(String(e));
                          }
                        }
                      }}
                      onOpenScreenSharePicker={() => setSharePickerOpen(true)}
                      onStopScreenShare={async () => {
                        setSharing(false);
                        setVoiceSession((s) => (s ? { ...s, sharing_screen: false, stream_title: null } : s));
                        setVoiceParticipants((prev) =>
                          prev.map((p) =>
                            p.user_id === boot.user_id ? { ...p, sharing_screen: false, stream_title: null } : p
                          )
                        );
                        await apiStopScreenShare();
                      }}
                      onWatchStream={(broadcasterId, watch) => {
                        setVoiceSession((s) =>
                          s ? { ...s, watching_broadcaster: watch ? broadcasterId : null } : s
                        );
                        void apiWatchStream(vch.space_id, vch.id, broadcasterId, watch);
                      }}
                      onOpenSoundboard={() => setSoundboardOpen((v) => !v)}
                      onSaveClip={() => void handleSaveClip()}
                      onSetPeerVolume={(uid, gain) => {
                        setPeerVolumes((p) => ({ ...p, [uid]: gain }));
                        void apiSetPeerVolume(uid, gain);
                      }}
                      onSetPeerMuted={(uid, m) => {
                        setPeerMuted((p) => ({ ...p, [uid]: m }));
                        void apiSetPeerMuted(uid, m);
                      }}
                      onContextMenu={handleContextMenu}
                      onBackToChat={() => setViewingVoiceChannelId(null)}
                    />
                  );
                })()}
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
                  spaces={boot.spaces}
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
                  polls={
                    currentChannel
                      ? currentSnap?.polls?.[currentChannel.id] ?? []
                      : []
                  }
                  members={currentSnap?.members ?? []}
                  roles={currentSnap?.roles ?? []}
                  profiles={boot.profiles}
                  customEmojis={boot.custom_emojis ?? []}
                  customStickers={boot.custom_stickers ?? []}
                  blobRevisions={blobRevisions}
                  blobTransfers={blobTransfers}
                  localBlobs={localBlobs}
                  stagedAttachments={stagedAttachments}
                  isDragHover={isDragHover}
                  localUserId={boot.user_id}
                  myPermissions={currentPermissions}
                  typingPeers={activeChannelTyping}
                  showMemberList={showMemberList}
                  compactMode={compactMode}
                  isDm={!!currentSpace?.is_dm}
                  dmAvatarSeed={dmPeerProfile?.user_id}
                  onToggleMemberList={() => setShowMemberList((v) => !v)}
                  onSendMessage={handleSendMessage}
                  onStageAttachments={(items) => setStagedAttachments((prev) => [...prev, ...items])}
                  onRemoveStagedAttachment={(hash) =>
                    setStagedAttachments((prev) => prev.filter((a) => a.hash !== hash))
                  }
                  onOpenRemix={(src, filename) => setRemixTarget({ open: true, src, filename })}
                  onStartDownload={handleStartDownload}
                  onPauseDownload={handlePauseDownload}
                  onCancelDownload={handleCancelDownload}
                  onEditMessage={handleEditMessage}
                  onDeleteMessage={handleDeleteMessage}
                  onTogglePin={handleTogglePin}
                  onCreateThread={handleCreateThread}
                  onOpenCreatePoll={() => setPollModalOpen(true)}
                  onVotePoll={handleVotePoll}
                  onTyping={() => {
                    if (currentSpaceId && currentChannel) {
                      void apiSendTyping(currentSpaceId, currentChannel.id);
                    }
                  }}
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
                          blobRevisions={blobRevisions}
                          onOpenFullProfile={() => setSettingsTab("profile")}
                        />
                      ) : (
                        <MemberList
                          members={currentSnap?.members ?? []}
                          roles={currentSnap?.roles ?? []}
                          profiles={boot.profiles}
                          blobRevisions={blobRevisions}
                          localUserId={boot.user_id}
                          myPermissions={currentPermissions}
                          ownerId={currentSpace?.owner_id}
                          onMessageMember={(uid) => void handleStartDm(uid)}
                          onManageRoles={() =>
                            currentSpace &&
                            setServerSettings({
                              open: true,
                              spaceId: currentSpace.id,
                              tab: "members",
                            })
                          }
                          onKickMember={(uid, name) => {
                            if (!currentSpace) return;
                            void apiKickMember(currentSpace.id, uid)
                              .then(async () => {
                                await loadSnapshot(currentSpace.id);
                                showToast(`Kicked ${name} & rotated SpaceKey`);
                              })
                              .catch((e) => showToast(String(e)));
                          }}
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
          selfSpeaking={speakingUserIds.includes(boot.user_id)}
          voiceChannelName={activeVoice?.name ?? null}
          voiceSpaceName={activeVoice?.spaceName ?? null}
          cameraOn={cameraOn}
          sharing={sharing}
          rnnoise={rnnoise}
          opusBitrateKbps={boot.config.audio.opus_bitrate_kbps}
          soundboardOpen={soundboardOpen}
          blobRevisions={blobRevisions}
          onToggleMute={() => {
            const next = !muted;
            setMuted(next);
            setVoiceSession((s) => (s ? { ...s, muted: next } : s));
            setVoiceParticipants((prev) =>
              prev.map((p) => (p.user_id === boot.user_id ? { ...p, muted: next } : p))
            );
            void apiSetVoiceMute(next);
          }}
          onToggleDeafen={() => {
            const next = !deafened;
            setDeafened(next);
            if (next) setMuted(true);
            setVoiceSession((s) =>
              s ? { ...s, deafened: next, muted: next ? true : s.muted } : s
            );
            setVoiceParticipants((prev) =>
              prev.map((p) =>
                p.user_id === boot.user_id
                  ? { ...p, deafened: next, muted: next ? true : p.muted }
                  : p
              )
            );
            void apiSetVoiceDeafen(next);
          }}
          onDisconnectVoice={() => void handleDisconnectVoice()}
          onFocusVoiceChannel={() => {
            if (activeVoice) {
              setActiveView("guild");
              setActiveSpaceId(activeVoice.spaceId);
              setViewingVoiceChannelId(activeVoice.channelId);
            }
          }}
          onToggleCamera={async () => {
            if (cameraOn) {
              setCameraOn(false);
              setVoiceSession((s) => (s ? { ...s, camera_on: false } : s));
              setVoiceParticipants((prev) =>
                prev.map((p) => (p.user_id === boot.user_id ? { ...p, camera_on: false } : p))
              );
              await apiStopCamera();
            } else {
              try {
                await apiStartCamera(boot.config.video.preferred_camera_index ?? 0, false);
                setCameraOn(true);
                setVoiceSession((s) => (s ? { ...s, camera_on: true } : s));
                setVoiceParticipants((prev) =>
                  prev.map((p) => (p.user_id === boot.user_id ? { ...p, camera_on: true } : p))
                );
              } catch (e) {
                showToast(String(e));
              }
            }
          }}
          onToggleShare={() => {
            if (sharing) {
              setSharing(false);
              setVoiceSession((s) => (s ? { ...s, sharing_screen: false, stream_title: null } : s));
              setVoiceParticipants((prev) =>
                prev.map((p) =>
                  p.user_id === boot.user_id ? { ...p, sharing_screen: false, stream_title: null } : p
                )
              );
              void apiStopScreenShare();
            } else {
              setSharePickerOpen(true);
            }
          }}
          onToggleSoundboard={() => setSoundboardOpen((v) => !v)}
          onSaveClip={() => void handleSaveClip()}
          onToggleRnnoise={() => {
            const next = !rnnoise;
            setRnnoise(next);
            void apiSetRnnoise(next);
          }}
          onOpenPopout={() => setPopoutOpen((v) => !v)}
          onOpenSettings={() => setSettingsTab("appearance")}
        />

        <SoundboardPopover
          open={soundboardOpen}
          clips={boot.soundboard_clips ?? []}
          spaces={boot.spaces}
          inVoice={!!activeVoice}
          onClose={() => setSoundboardOpen(false)}
          onPlayClip={(id) => void handlePlaySoundboard(id)}
        />
      </div>

      <AnimatePresence>
        {popoutOpen && (
          <ProfilePopout
            profile={boot.profile}
            blobRevisions={blobRevisions}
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
            soundboardClips={boot.soundboard_clips ?? []}
            micLevelDb={micLevelDb}
            blobRevisions={blobRevisions}
            activeTheme={activeTheme}
            compactMode={compactMode}
            onClose={() => setSettingsTab(null)}
            onChangeTheme={(t) => setActiveTheme(t)}
            onToggleCompact={() => setCompactMode((v) => !v)}
            onSaveProfile={handleSaveProfile}
            onSaveSpaceMemberProfile={handleSaveSpaceMemberProfile}
            onSaveConfig={handleSaveConfig}
            onToast={showToast}
          />
        )}
      </AnimatePresence>

      <CreateJoinServerModal
        open={cjModal.open}
        initialTab={cjModal.tab}
        onClose={() => setCjModal((p) => ({ ...p, open: false }))}
        onCreate={handleCreateGuild}
        onJoin={handleJoinGuild}
      />

      <InviteModal
        open={!!inviteSpace}
        space={inviteSpace}
        blobRevisions={blobRevisions}
        canManageGuild={
          inviteSpace?.id === currentSpaceId
            ? (BigInt(currentPermissions) & BigInt(PERMISSIONS.ADMINISTRATOR)) !== 0n ||
              (BigInt(currentPermissions) & BigInt(PERMISSIONS.MANAGE_GUILD)) !== 0n
            : true
        }
        onGenerate={apiGenerateInviteTicket}
        onClose={() => setInviteSpace(null)}
        onToast={showToast}
      />

      <DmConnectModal
        open={dmConnectModal.open}
        initialTab={dmConnectModal.tab}
        profiles={boot.profiles}
        localUserId={boot.user_id}
        onClose={() => setDmConnectModal((p) => ({ ...p, open: false }))}
        onCreateGroupDm={handleCreateGroupDm}
        onGenerateFriendTicket={apiGenerateFriendTicket}
        onAddFriend={handleAddFriend}
        onToast={showToast}
      />

      <ChannelEditorModal
        open={channelModal.open}
        editing={channelModal.editing}
        initialKind={channelModal.kind}
        categories={(currentSnap?.channels ?? []).filter((c) => c.kind === "Category")}
        onClose={() => setChannelModal((p) => ({ ...p, open: false }))}
        onCreate={async (name, kind, topic, categoryId, bitrateKbps) => {
          if (!activeSpaceId) return;
          const ch = await apiCreateChannel(activeSpaceId, name, kind, categoryId, topic, bitrateKbps);
          await loadSnapshot(activeSpaceId);
          if (ch.kind !== "Voice" && ch.kind !== "Category") setActiveChannelId(ch.id);
          showToast(`Created ${ch.kind} channel #${ch.name}`);
        }}
        onUpdate={async (channelId, name, topic, categoryId, position, bitrateKbps) => {
          if (!activeSpaceId) return;
          await apiUpdateChannel(activeSpaceId, channelId, name, topic, categoryId, position, bitrateKbps);
          await loadSnapshot(activeSpaceId);
          showToast(`Updated #${name}`);
        }}
        onDelete={async (channelId) => {
          if (!activeSpaceId) return;
          await apiDeleteChannel(activeSpaceId, channelId);
          const snap = await loadSnapshot(activeSpaceId);
          if (activeChannelId === channelId) {
            setActiveChannelId(snap.channels.find((c) => c.kind === "Text")?.id ?? null);
          }
          showToast("Channel deleted");
        }}
      />

      <CreatePollModal
        open={pollModalOpen}
        onClose={() => setPollModalOpen(false)}
        onCreate={handleCreatePoll}
      />

      <ServerSettingsModal
        open={serverSettings.open}
        initialTab={serverSettings.tab}
        space={srvSettingsSpace}
        roles={srvSettingsSnap?.roles ?? []}
        members={srvSettingsSnap?.members ?? []}
        customEmojis={boot.custom_emojis ?? []}
        customStickers={boot.custom_stickers ?? []}
        soundboardClips={boot.soundboard_clips ?? []}
        blobRevisions={blobRevisions}
        profiles={boot.profiles}
        localUserId={boot.user_id}
        myPermissions={srvSettingsSnap?.my_permissions ?? currentPermissions}
        onClose={() => setServerSettings((p) => ({ ...p, open: false }))}
        onUpdateSpace={async (name, description, vanitySlug, iconBlob, bannerBlob, splashBlob) => {
          if (!srvSettingsSpace) return;
          const updated = await apiUpdateSpace(
            srvSettingsSpace.id,
            name,
            description,
            vanitySlug,
            iconBlob,
            bannerBlob,
            splashBlob
          );
          setBoot((prev) =>
            prev
              ? { ...prev, spaces: prev.spaces.map((s) => (s.id === updated.id ? updated : s)) }
              : prev
          );
        }}
        onLeaveSpace={async () => {
          if (srvSettingsSpace) await handleLeaveSpace(srvSettingsSpace);
        }}
        onUpsertRole={async (roleId, name, colorRgb, hoisted, position, permissionsMask, mentionable) => {
          if (!srvSettingsSpace) throw new Error("No server selected");
          const saved = await apiUpsertGuildRole(
            srvSettingsSpace.id,
            roleId,
            name,
            colorRgb,
            hoisted,
            position,
            permissionsMask,
            mentionable
          );
          await loadSnapshot(srvSettingsSpace.id);
          return saved;
        }}
        onDeleteRole={async (roleId) => {
          if (!srvSettingsSpace) return;
          await apiDeleteGuildRole(srvSettingsSpace.id, roleId);
          await loadSnapshot(srvSettingsSpace.id);
        }}
        onSetMemberRoles={async (targetUserId, roleIds) => {
          if (!srvSettingsSpace) return;
          await apiSetMemberGuildRoles(srvSettingsSpace.id, targetUserId, roleIds);
          await loadSnapshot(srvSettingsSpace.id);
        }}
        onKickMember={async (targetUserId) => {
          if (!srvSettingsSpace) return;
          await apiKickMember(srvSettingsSpace.id, targetUserId);
          await loadSnapshot(srvSettingsSpace.id);
        }}
        onUpsertEmoji={async (emojiId, name, blobHash, mime, animated) => {
          if (!srvSettingsSpace) return;
          const saved = await apiUpsertCustomEmoji(
            srvSettingsSpace.id,
            emojiId,
            name,
            blobHash,
            mime,
            animated
          );
          setBoot((prev) => {
            if (!prev) return prev;
            const list = prev.custom_emojis ?? [];
            const exists = list.some((e) => e.id === saved.id);
            return {
              ...prev,
              custom_emojis: exists
                ? list.map((e) => (e.id === saved.id ? saved : e))
                : [...list, saved],
            };
          });
        }}
        onDeleteEmoji={async (emojiId) => {
          if (!srvSettingsSpace) return;
          await apiDeleteCustomEmoji(srvSettingsSpace.id, emojiId);
          setBoot((prev) =>
            prev
              ? { ...prev, custom_emojis: (prev.custom_emojis ?? []).filter((e) => e.id !== emojiId) }
              : prev
          );
          showToast("Deleted emoji");
        }}
        onUpsertSticker={async (stickerId, name, description, tags, blobHash, mime, animated) => {
          if (!srvSettingsSpace) return;
          const saved = await apiUpsertCustomSticker(
            srvSettingsSpace.id,
            stickerId,
            name,
            description,
            tags,
            blobHash,
            mime,
            animated
          );
          setBoot((prev) => {
            if (!prev) return prev;
            const list = prev.custom_stickers ?? [];
            const exists = list.some((s) => s.id === saved.id);
            return {
              ...prev,
              custom_stickers: exists
                ? list.map((s) => (s.id === saved.id ? saved : s))
                : [...list, saved],
            };
          });
        }}
        onDeleteSticker={async (stickerId) => {
          if (!srvSettingsSpace) return;
          await apiDeleteCustomSticker(srvSettingsSpace.id, stickerId);
          setBoot((prev) =>
            prev
              ? { ...prev, custom_stickers: (prev.custom_stickers ?? []).filter((s) => s.id !== stickerId) }
              : prev
          );
          showToast("Deleted sticker");
        }}
        onUpsertSoundboard={async (clipId, name, emoji, blobHash, mime, durationMs, volumePct) => {
          if (!srvSettingsSpace) return;
          const saved = await apiUpsertSoundboardClip(
            srvSettingsSpace.id,
            clipId,
            name,
            emoji,
            blobHash,
            mime,
            durationMs,
            volumePct
          );
          setBoot((prev) => {
            if (!prev) return prev;
            const list = prev.soundboard_clips ?? [];
            const exists = list.some((c) => c.id === saved.id);
            return {
              ...prev,
              soundboard_clips: exists
                ? list.map((c) => (c.id === saved.id ? saved : c))
                : [...list, saved],
            };
          });
        }}
        onDeleteSoundboard={async (clipId) => {
          if (!srvSettingsSpace) return;
          await apiDeleteSoundboardClip(srvSettingsSpace.id, clipId);
          setBoot((prev) =>
            prev
              ? { ...prev, soundboard_clips: (prev.soundboard_clips ?? []).filter((c) => c.id !== clipId) }
              : prev
          );
          showToast("Deleted soundboard clip");
        }}
        onPlaySoundboard={(clipId) => void handlePlaySoundboard(clipId)}
        onToast={showToast}
      />

      <ScreenSharePickerModal
        open={sharePickerOpen}
        defaultHeight={boot.config.video.preferred_height}
        defaultFps={boot.config.video.preferred_fps}
        defaultSystemAudio={boot.config.video.capture_system_audio}
        onClose={() => setSharePickerOpen(false)}
        onStartShare={async ({ sourceId, width, height, fps, systemAudio, title }) => {
          try {
            await apiStartScreenShare(sourceId, width, height, fps, systemAudio, title);
            setSharing(true);
            setVoiceSession((s) => (s ? { ...s, sharing_screen: true, stream_title: title } : s));
            setVoiceParticipants((prev) =>
              prev.map((p) =>
                p.user_id === boot.user_id
                  ? { ...p, sharing_screen: true, stream_title: title }
                  : p
              )
            );
            showToast(`Sharing "${title}" (${height >= 2160 ? "4K" : `${height}p`} ${fps}fps)`);
          } catch (e) {
            showToast(String(e));
          }
        }}
      />

      <ClipSavedModal
        clip={savedClip}
        spaces={boot.spaces}
        channelsBySpace={Object.fromEntries(
          Object.entries(snapshots).map(([sid, sn]) => [sid, sn.channels])
        )}
        activeSpaceId={currentSpaceId}
        activeChannelId={currentChannel?.id ?? null}
        onClose={() => setSavedClip(null)}
        onSaveTrimmed={async (startMs, endMs) => {
          try {
            const trimmed = await apiSaveClip(startMs, endMs);
            setSavedClip(trimmed);
            showToast(`Applied trim (${(trimmed.duration_ms / 1000).toFixed(1)}s)`);
          } catch (e) {
            showToast(String(e));
          }
        }}
        onShareToChannel={async (spId, chId, clip) => {
          await apiSendMessage(spId, chId, "", null, [
            {
              hash: clip.hash,
              filename: clip.filename,
              mime: clip.mime,
              size_bytes: clip.size_bytes,
            },
          ]);
          await loadSnapshot(spId);
          showToast(`Shared clip to chat`);
        }}
      />

      <ImageRemixModal
        open={remixTarget.open}
        initialSrc={remixTarget.src}
        initialFilename={remixTarget.filename}
        customEmojis={boot.custom_emojis ?? []}
        customStickers={boot.custom_stickers ?? []}
        blobRevisions={blobRevisions}
        onClose={() => setRemixTarget((p) => ({ ...p, open: false }))}
        onAttach={(att) => setStagedAttachments((prev) => [...prev, att])}
        onToast={showToast}
      />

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
