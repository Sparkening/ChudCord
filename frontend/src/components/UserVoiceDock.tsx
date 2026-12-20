import React from "react";
import { AnimatePresence, motion } from "motion/react";
import {
  AudioLines,
  Film,
  Headphones,
  HeadphoneOff,
  Mic,
  MicOff,
  MonitorUp,
  PhoneOff,
  Settings,
  Signal,
  Video,
  Volume2,
} from "lucide-react";
import { Avatar } from "./Avatar";
import { displayNameClass } from "../lib/customization";
import { EASE_FLUID, TRANSITION_EXIT } from "../lib/motion";
import type { UserProfile } from "../lib/types";

interface UserVoiceDockProps {
  profile: UserProfile;
  muted: boolean;
  deafened: boolean;
  selfSpeaking: boolean;
  voiceChannelName: string | null;
  voiceSpaceName: string | null;
  cameraOn: boolean;
  sharing: boolean;
  rnnoise: boolean;
  opusBitrateKbps: number;
  soundboardOpen: boolean;
  blobRevisions?: Record<string, number>;
  onToggleMute: () => void;
  onToggleDeafen: () => void;
  onDisconnectVoice: () => void;
  onFocusVoiceChannel: () => void;
  onToggleCamera: () => void;
  onToggleShare: () => void;
  onToggleSoundboard: () => void;
  onSaveClip: () => void;
  onToggleRnnoise: () => void;
  onOpenPopout: () => void;
  onOpenSettings: () => void;
}

export const UserVoiceDock: React.FC<UserVoiceDockProps> = ({
  profile,
  muted,
  deafened,
  selfSpeaking,
  voiceChannelName,
  voiceSpaceName,
  cameraOn,
  sharing,
  rnnoise,
  opusBitrateKbps,
  soundboardOpen,
  blobRevisions,
  onToggleMute,
  onToggleDeafen,
  onDisconnectVoice,
  onFocusVoiceChannel,
  onToggleCamera,
  onToggleShare,
  onToggleSoundboard,
  onSaveClip,
  onToggleRnnoise,
  onOpenPopout,
  onOpenSettings,
}) => {
  return (
    <div className="floating-dock">
      <AnimatePresence initial={false}>
        {voiceChannelName && (
          <motion.div
            key="voice-panel"
            initial={{ height: 0, opacity: 0 }}
            animate={{ height: "auto", opacity: 1, transition: { duration: 0.24, ease: EASE_FLUID } }}
            exit={{ height: 0, opacity: 0, transition: TRANSITION_EXIT }}
            style={{ overflow: "hidden" }}
          >
            <div className="voice-panel">
              <div className="voice-panel-top">
                <button
                  type="button"
                  className="voice-status-btn"
                  onClick={onFocusVoiceChannel}
                  title="Open Voice Stage"
                >
                  <div className="voice-connected-title">
                    <Signal size={14} />
                    <span>Voice Connected</span>
                    <span className="voice-bitrate-tag">{opusBitrateKbps} kbps</span>
                  </div>
                  <div className="voice-connected-sub">
                    {voiceChannelName} / {voiceSpaceName ?? "Guild"}
                  </div>
                </button>
                <button
                  className="dock-icon-btn danger"
                  title="Disconnect"
                  onClick={onDisconnectVoice}
                >
                  <PhoneOff size={15} />
                </button>
              </div>
              <div className="voice-actions-row-5">
                <button
                  className={`voice-pill-btn${cameraOn ? " on" : ""}`}
                  title={cameraOn ? "Turn Off Camera" : "Turn On Camera"}
                  onClick={onToggleCamera}
                >
                  <Video size={15} />
                </button>
                <button
                  className={`voice-pill-btn${sharing ? " on" : ""}`}
                  title={sharing ? "Stop Screen Share" : "Share Screen (Up to 4K60)"}
                  onClick={onToggleShare}
                >
                  <MonitorUp size={15} />
                </button>
                <button
                  className={`voice-pill-btn${soundboardOpen ? " on" : ""}`}
                  title="Soundboard"
                  onClick={onToggleSoundboard}
                >
                  <Volume2 size={15} />
                </button>
                <button
                  className="voice-pill-btn"
                  title="Save Clip (Alt+C)"
                  onClick={onSaveClip}
                >
                  <Film size={15} />
                </button>
                <button
                  className={`voice-pill-btn${rnnoise ? " on" : ""}`}
                  title="Noise Suppression (RNNoise)"
                  onClick={onToggleRnnoise}
                >
                  <AudioLines size={15} />
                </button>
              </div>
            </div>
          </motion.div>
        )}
      </AnimatePresence>

      <div className="user-dock-row">
        <button className="user-dock-profile" onClick={onOpenPopout} title="View Profile & Status">
          <Avatar
            name={profile.display_name}
            seed={profile.user_id}
            blobHash={profile.avatar_blob}
            revision={profile.avatar_blob ? blobRevisions?.[profile.avatar_blob] : undefined}
            size={34}
            status={profile.presence}
            speaking={selfSpeaking && !muted}
            borderColor="var(--bg-elevated)"
            decoration={profile.avatar_decoration}
          />
          <div className="user-dock-names">
            <span className={`user-dock-display ${displayNameClass(profile.display_name_style)}`}>
              {profile.display_name}
            </span>
            <span className="user-dock-status">
              {profile.custom_status_text
                ? `"${profile.custom_status_text}"`
                : profile.presence === "DoNotDisturb"
                ? "Do Not Disturb"
                : profile.presence}
            </span>
          </div>
        </button>

        <div className="dock-controls">
          <button
            className={`dock-icon-btn${muted ? " danger" : ""}`}
            title={muted ? "Unmute" : "Mute"}
            onClick={onToggleMute}
          >
            {muted ? <MicOff size={17} /> : <Mic size={17} />}
          </button>
          <button
            className={`dock-icon-btn${deafened ? " danger" : ""}`}
            title={deafened ? "Undeafen" : "Deafen"}
            onClick={onToggleDeafen}
          >
            {deafened ? <HeadphoneOff size={17} /> : <Headphones size={17} />}
          </button>
          <button className="dock-icon-btn" title="User Settings" onClick={onOpenSettings}>
            <Settings size={17} />
          </button>
        </div>
      </div>
    </div>
  );
};
