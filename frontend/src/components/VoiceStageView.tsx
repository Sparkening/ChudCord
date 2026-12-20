import React, { useMemo, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import {
  Activity,
  Film,
  HeadphoneOff,
  Headphones,
  Maximize2,
  Mic,
  MicOff,
  Minimize2,
  MonitorOff,
  MonitorUp,
  PhoneOff,
  Radio,
  Signal,
  Video,
  VideoOff,
  Volume2,
} from "lucide-react";
import { Avatar } from "./Avatar";
import { VideoCanvas } from "./VideoCanvas";
import { displayNameClass } from "../lib/customization";
import { EASE_FLUID, TRANSITION_EXIT } from "../lib/motion";
import type {
  ActiveVoiceSession,
  Channel,
  ContextMenuItem,
  SoundboardPlayedEvent,
  UserProfile,
  VideoStreamStats,
  VoiceParticipant,
} from "../lib/types";

interface VoiceStageViewProps {
  channel: Channel;
  spaceName: string;
  session: ActiveVoiceSession | null;
  participants: VoiceParticipant[];
  speakingUserIds: string[];
  profiles: Record<string, UserProfile>;
  blobRevisions: Record<string, number>;
  localUserId: string;
  opusBitrateKbps: number;
  videoBgMode: string;
  relayViewerCount: number;
  isRelayTreeActive: boolean;
  deviceWarning: string | null;
  peerVolumes: Record<string, number>;
  peerMuted: Record<string, boolean>;
  floatingSounds: SoundboardPlayedEvent[];
  onJoinVoice: () => void;
  onDisconnect: () => void;
  onToggleMute: () => void;
  onToggleDeafen: () => void;
  onToggleCamera: () => void;
  onOpenScreenSharePicker: () => void;
  onStopScreenShare: () => void;
  onWatchStream: (broadcasterId: string, watch: boolean) => void;
  onOpenSoundboard: () => void;
  onSaveClip: () => void;
  onSetPeerVolume: (userId: string, gain: number) => void;
  onSetPeerMuted: (userId: string, muted: boolean) => void;
  onContextMenu: (e: React.MouseEvent, items: ContextMenuItem[]) => void;
  onBackToChat: () => void;
}

export const VoiceStageView: React.FC<VoiceStageViewProps> = ({
  channel,
  spaceName,
  session,
  participants,
  speakingUserIds,
  profiles,
  blobRevisions,
  localUserId,
  opusBitrateKbps,
  videoBgMode,
  relayViewerCount,
  isRelayTreeActive,
  deviceWarning,
  peerVolumes,
  peerMuted,
  floatingSounds,
  onJoinVoice,
  onDisconnect,
  onToggleMute,
  onToggleDeafen,
  onToggleCamera,
  onOpenScreenSharePicker,
  onStopScreenShare,
  onWatchStream,
  onOpenSoundboard,
  onSaveClip,
  onSetPeerVolume,
  onSetPeerMuted,
  onContextMenu,
  onBackToChat,
}) => {
  const [spotlightId, setSpotlightId] = useState<string | null>(null);
  const [statsOpen, setStatsOpen] = useState(false);
  const [streamStats, setStreamStats] = useState<VideoStreamStats | null>(null);

  const inThisChannel = session?.channel_id === channel.id;
  const channelParticipants = useMemo(
    () => participants.filter((p) => p.channel_id === channel.id),
    [participants, channel.id]
  );
  const speakingSet = useMemo(() => new Set(speakingUserIds), [speakingUserIds]);

  const activeStreamer = useMemo(() => {
    if (spotlightId) {
      return channelParticipants.find((p) => p.user_id === spotlightId) ?? null;
    }
    return (
      channelParticipants.find((p) => p.sharing_screen) ??
      channelParticipants.find((p) => p.camera_on) ??
      null
    );
  }, [channelParticipants, spotlightId]);

  const openPeerMenu = (e: React.MouseEvent, p: VoiceParticipant, name: string) => {
    if (p.user_id === localUserId) return;
    const mutedLocal = !!peerMuted[p.user_id];
    const currentVol = Math.round((peerVolumes[p.user_id] ?? 1.0) * 100);
    onContextMenu(e, [
      {
        label: mutedLocal ? `Unmute ${name} Locally` : `Mute ${name} Locally`,
        onClick: () => onSetPeerMuted(p.user_id, !mutedLocal),
      },
      {
        label: `Volume: 50% (now ${currentVol}%)`,
        separatorBefore: true,
        onClick: () => onSetPeerVolume(p.user_id, 0.5),
      },
      {
        label: "Volume: 100%",
        onClick: () => onSetPeerVolume(p.user_id, 1.0),
      },
      {
        label: "Volume: 150%",
        onClick: () => onSetPeerVolume(p.user_id, 1.5),
      },
      {
        label: "Volume: 200%",
        onClick: () => onSetPeerVolume(p.user_id, 2.0),
      },
    ]);
  };

  return (
    <main className="voice-stage-view">
      {/* Top 48px Call Header */}
      <header className="main-header voice-stage-header">
        <div className="main-header-left">
          {channel.kind === "Stage" ? <Radio size={18} color="var(--text-muted)" /> : <Volume2 size={18} color="var(--text-muted)" />}
          <span className="main-header-title">{channel.name}</span>
          <span className="voice-bitrate-tag">{channel.bitrate_kbps || opusBitrateKbps} kbps Opus</span>
          {channel.topic && <span className="main-header-topic">{channel.topic}</span>}
        </div>
        <div className="main-header-actions">
          <div style={{ position: "relative" }}>
            <button
              className={`header-icon-btn${statsOpen ? " active" : ""}`}
              title="Stream & Connection Stats"
              onClick={() => setStatsOpen((v) => !v)}
            >
              <Activity size={17} />
            </button>
            <AnimatePresence>
              {statsOpen && (
                <motion.div
                  className="voice-stats-popover"
                  initial={{ opacity: 0, y: -6, scale: 0.96 }}
                  animate={{ opacity: 1, y: 0, scale: 1, transition: { duration: 0.16, ease: EASE_FLUID } }}
                  exit={{ opacity: 0, y: -4, scale: 0.96, transition: TRANSITION_EXIT }}
                >
                  <div className="voice-stats-title">
                    <Signal size={14} color="var(--green)" />
                    <span>P2P Media Diagnostics</span>
                  </div>
                  <div className="voice-stats-row">
                    <span>Transport</span>
                    <strong>Iroh QUIC Direct</strong>
                  </div>
                  <div className="voice-stats-row">
                    <span>Audio Codec</span>
                    <strong>Opus {opusBitrateKbps} kbps Stereo</strong>
                  </div>
                  <div className="voice-stats-row">
                    <span>Video Codec</span>
                    <strong>Tile-Delta SIMD</strong>
                  </div>
                  {streamStats && (
                    <>
                      <div className="voice-stats-row">
                        <span>Resolution</span>
                        <strong>{streamStats.width}×{streamStats.height}</strong>
                      </div>
                      <div className="voice-stats-row">
                        <span>Framerate</span>
                        <strong>{Math.round(streamStats.fps)} FPS</strong>
                      </div>
                      <div className="voice-stats-row">
                        <span>Bitrate</span>
                        <strong>{(streamStats.bitrateKbps / 1000).toFixed(1)} Mbps</strong>
                      </div>
                      <div className="voice-stats-row">
                        <span>Relay Hops</span>
                        <strong>{streamStats.hopCount === 0 ? "Local" : `${streamStats.hopCount}-hop`}</strong>
                      </div>
                    </>
                  )}
                  <div className="voice-stats-row">
                    <span>Viewers</span>
                    <strong>
                      {relayViewerCount} {isRelayTreeActive ? "(2-hop Tree)" : "(Direct)"}
                    </strong>
                  </div>
                </motion.div>
              )}
            </AnimatePresence>
          </div>
          <button className="btn-secondary" style={{ padding: "5px 10px", fontSize: 12 }} onClick={onBackToChat}>
            Chat
          </button>
        </div>
      </header>

      {deviceWarning && (
        <div className="voice-warning-banner">{deviceWarning}</div>
      )}

      {/* Main Stage Content */}
      <div className="voice-stage-body">
        {!inThisChannel && (
          <div className="voice-join-hero">
            <div className="voice-join-icon">
              <Volume2 size={32} />
            </div>
            <h2>{channel.name}</h2>
            <p>
              {channelParticipants.length > 0
                ? `${channelParticipants.length} connected in ${spaceName}`
                : `No one else is in this voice channel yet — ${spaceName}`}
            </p>
            <button className="btn-brand" onClick={onJoinVoice}>
              Join Voice ({channel.bitrate_kbps || 384} kbps)
            </button>
          </div>
        )}

        {inThisChannel && (
          <>
            {/* Floating Soundboard / Entrance Indicators */}
            <div className="voice-soundboard-floaters" aria-live="polite">
              <AnimatePresence>
                {floatingSounds.map((ev, i) => {
                  const prof = profiles[ev.user_id];
                  return (
                    <motion.div
                      key={`${ev.clip_id}-${ev.user_id}-${i}`}
                      className="soundboard-floater-pill"
                      initial={{ opacity: 0, y: 12, scale: 0.9 }}
                      animate={{ opacity: 1, y: 0, scale: 1, transition: { duration: 0.2, ease: EASE_FLUID } }}
                      exit={{ opacity: 0, y: -12, scale: 0.92, transition: TRANSITION_EXIT }}
                    >
                      <span className="soundboard-floater-emoji">{ev.emoji}</span>
                      <span>
                        <strong>{prof?.display_name ?? "Peer"}</strong>{" "}
                        {ev.is_entrance ? "entered with" : "played"} <em>{ev.clip_name}</em>
                      </span>
                    </motion.div>
                  );
                })}
              </AnimatePresence>
            </div>

            {/* Spotlight Stream / Camera View */}
            {activeStreamer && (activeStreamer.sharing_screen || activeStreamer.camera_on) && (
              <div className="voice-spotlight-wrap">
                <div className="voice-spotlight-card">
                  {(() => {
                    const isSelf = activeStreamer.user_id === localUserId;
                    const isScreen = activeStreamer.sharing_screen;
                    const key = isSelf
                      ? `local:${isScreen ? "screen" : "camera"}`
                      : `remote:${activeStreamer.user_id}:${isScreen ? "screen" : "camera"}`;
                    const prof = profiles[activeStreamer.user_id];
                    const watching = isSelf || session?.watching_broadcaster === activeStreamer.user_id;
                    return (
                      <>
                        {watching || !isScreen ? (
                          <VideoCanvas
                            streamKey={key}
                            label={
                              activeStreamer.stream_title ||
                              `${prof?.display_name ?? "Peer"} — ${isScreen ? "4K60 Screen" : "Camera"}`
                            }
                            mode={isScreen ? "screen" : "webcam"}
                            bgMode={videoBgMode}
                            onStats={setStreamStats}
                          />
                        ) : (
                          <div className="voice-stream-optin">
                            <MonitorUp size={36} />
                            <div style={{ fontWeight: 700, fontSize: 16 }}>
                              {prof?.display_name ?? "Peer"} is streaming
                            </div>
                            <button
                              className="btn-brand"
                              onClick={() => onWatchStream(activeStreamer.user_id, true)}
                            >
                              Watch Stream
                            </button>
                          </div>
                        )}
                        <div className="voice-spotlight-overlay">
                          <span className="live-pill">LIVE</span>
                          <span className="voice-spotlight-label">
                            {prof?.display_name ?? "Peer"}
                            {activeStreamer.stream_title ? ` · ${activeStreamer.stream_title}` : ""}
                          </span>
                          {streamStats && (
                            <span className="voice-spotlight-meta">
                              {streamStats.height >= 2160 ? "4K" : `${streamStats.height}p`} · {Math.round(streamStats.fps)} FPS
                            </span>
                          )}
                          <div style={{ flex: 1 }} />
                          {!isSelf && isScreen && (
                            <button
                              className="voice-overlay-btn"
                              onClick={() => onWatchStream(activeStreamer.user_id, !watching)}
                            >
                              {watching ? "Stop Watching" : "Watch"}
                            </button>
                          )}
                          <button
                            className="voice-overlay-btn"
                            title={spotlightId ? "Return to Grid" : "Expand"}
                            onClick={() =>
                              setSpotlightId((curr) =>
                                curr === activeStreamer.user_id ? null : activeStreamer.user_id
                              )
                            }
                          >
                            {spotlightId ? <Minimize2 size={14} /> : <Maximize2 size={14} />}
                          </button>
                        </div>
                      </>
                    );
                  })()}
                </div>
              </div>
            )}

            {/* Responsive Participant Tile Grid */}
            <div className={`voice-tile-grid${activeStreamer ? " compact-strip" : ""}`}>
              {channelParticipants.map((p) => {
                const prof = profiles[p.user_id];
                const name = prof?.display_name ?? p.user_id.slice(0, 8);
                const isSpeaking = speakingSet.has(p.user_id) && !p.muted;
                const isSelf = p.user_id === localUserId;
                const volPct = Math.round((peerVolumes[p.user_id] ?? 1.0) * 100);
                const localMuted = !!peerMuted[p.user_id];
                const bannerBg = prof?.accent_primary
                  ? `radial-gradient(circle at 50% 35%, ${prof.accent_primary}44, var(--bg-card) 72%)`
                  : "var(--bg-card)";

                return (
                  <motion.div
                    key={p.user_id}
                    layout
                    className={`voice-tile${isSpeaking ? " speaking" : ""}${spotlightId === p.user_id ? " focused" : ""}`}
                    style={{ background: bannerBg }}
                    onClick={() =>
                      setSpotlightId((curr) => (curr === p.user_id ? null : p.user_id))
                    }
                    onContextMenu={(e) => openPeerMenu(e, p, name)}
                  >
                    {p.camera_on && !activeStreamer ? (
                      <VideoCanvas
                        streamKey={isSelf ? "local:camera" : `remote:${p.user_id}:camera`}
                        label={name}
                        mode="webcam"
                        bgMode={videoBgMode}
                      />
                    ) : (
                      <Avatar
                        name={name}
                        seed={p.user_id}
                        blobHash={prof?.avatar_blob}
                        revision={prof?.avatar_blob ? blobRevisions[prof.avatar_blob] : undefined}
                        size={activeStreamer ? 44 : 68}
                        speaking={isSpeaking}
                        decoration={prof?.avatar_decoration}
                      />
                    )}

                    <div className="voice-tile-footer">
                      <span className={`voice-tile-name ${displayNameClass(prof?.display_name_style)}`}>
                        {name}
                      </span>
                      <div className="voice-tile-badges">
                        {p.sharing_screen && <span className="live-pill">LIVE</span>}
                        {localMuted && <span className="voice-muted-tag">LOCAL MUTED</span>}
                        {!localMuted && !isSelf && volPct !== 100 && (
                          <span className="voice-vol-tag">{volPct}%</span>
                        )}
                        {p.deafened ? (
                          <HeadphoneOff size={13} color="var(--red)" />
                        ) : p.muted ? (
                          <MicOff size={13} color="var(--red)" />
                        ) : null}
                      </div>
                    </div>
                  </motion.div>
                );
              })}
            </div>
          </>
        )}
      </div>

      {/* Bottom Centered Discord Call Control Bar */}
      {inThisChannel && (
        <div className="voice-control-bar-wrap">
          <div className="voice-control-bar">
            <button
              className={`vc-btn${session?.muted ? " danger" : ""}`}
              title={session?.muted ? "Unmute" : "Mute"}
              onClick={onToggleMute}
            >
              {session?.muted ? <MicOff size={19} /> : <Mic size={19} />}
            </button>
            <button
              className={`vc-btn${session?.deafened ? " danger" : ""}`}
              title={session?.deafened ? "Undeafen" : "Deafen"}
              onClick={onToggleDeafen}
            >
              {session?.deafened ? <HeadphoneOff size={19} /> : <Headphones size={19} />}
            </button>
            <button
              className={`vc-btn${session?.camera_on ? " active" : ""}`}
              title={session?.camera_on ? "Turn Off Camera" : "Turn On Camera"}
              onClick={onToggleCamera}
            >
              {session?.camera_on ? <Video size={19} /> : <VideoOff size={19} />}
            </button>
            <button
              className={`vc-btn${session?.sharing_screen ? " active" : ""}`}
              title={session?.sharing_screen ? "Stop Screen Share" : "Share Your Screen (Up to 4K60)"}
              onClick={session?.sharing_screen ? onStopScreenShare : onOpenScreenSharePicker}
            >
              {session?.sharing_screen ? <MonitorOff size={19} /> : <MonitorUp size={19} />}
            </button>
            <button
              className="vc-btn"
              title="Soundboard"
              onClick={onOpenSoundboard}
            >
              <Volume2 size={19} />
            </button>
            <button
              className="vc-btn"
              title="Save Clip (Alt+C)"
              onClick={onSaveClip}
            >
              <Film size={19} />
            </button>
            <button
              className="vc-btn hangup"
              title="Disconnect"
              onClick={onDisconnect}
            >
              <PhoneOff size={19} />
            </button>
          </div>
        </div>
      )}
    </main>
  );
};
