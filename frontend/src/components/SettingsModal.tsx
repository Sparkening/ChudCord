import React, { useEffect, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import {
  Check,
  Film,
  Gamepad2,
  HardDrive,
  Keyboard,
  MessageSquare,
  Mic,
  Palette,
  Pencil,
  Pipette,
  Play,
  Plus,
  Search,
  Shield,
  Upload,
  User,
  X,
} from "lucide-react";
import {
  AVATAR_DECORATIONS,
  DISPLAY_NAME_STYLES,
  ENTRANCE_SOUNDS,
  PROFILE_EFFECTS,
  PROFILE_FRAMES,
  TYPING_STYLES,
  VIDEO_BACKGROUNDS,
  displayNameClass,
  profileEffectClass,
  profileFrameClass,
} from "../lib/customization";
import {
  apiListAudioDevices,
  apiListCameras,
  apiPickFiles,
  apiPlaySoundboardClip,
  apiSetMicTest,
  apiSetVideoBackground,
  apiStartCamera,
  apiStopCamera,
  blobUrl,
  isTauri,
} from "../lib/bridge";
import { EASE_FLUID, SPRING_GLIDE, SPRING_POP, TRANSITION_EXIT } from "../lib/motion";
import { Avatar } from "./Avatar";
import { VideoCanvas } from "./VideoCanvas";
import type {
  AppConfig,
  AudioDevicesList,
  BaseThemeId,
  CameraDeviceInfo,
  ColorThemeId,
  SoundboardClip,
  Space,
  SpaceMemberProfile,
  ThemeId,
  UserProfile,
} from "../lib/types";

const DARK_BASE_THEMES: { id: BaseThemeId; color: string; label: string }[] = [
  { id: "ash", color: "#313338", label: "Ash" },
  { id: "dark", color: "#1a1a1e", label: "Dark" },
  { id: "onyx", color: "#050506", label: "Onyx" },
];

const COLOUR_THEMES: { id: ColorThemeId; name: string; gradient: string }[] = [
  { id: "blurple-twilight", name: "Twilight", gradient: "linear-gradient(135deg, #4f46e5, #1e1b4b)" },
  { id: "sunset", name: "Sunset", gradient: "linear-gradient(135deg, #ea580c, #be185d)" },
  { id: "crimson-velvet", name: "Crimson", gradient: "linear-gradient(135deg, #be123c, #270a14)" },
  { id: "mint-apple", name: "Mint", gradient: "linear-gradient(135deg, #10b981, #0ea5e9)" },
  { id: "chroma-glow", name: "Chroma", gradient: "linear-gradient(135deg, #3b82f6, #a855f7, #ec4899)" },
  { id: "forest", name: "Forest", gradient: "linear-gradient(135deg, #166534, #0f1712)" },
  { id: "midnight", name: "Midnight", gradient: "linear-gradient(135deg, #1e3a8a, #06b6d4)" },
  { id: "cyberpunk", name: "Cyberpunk", gradient: "linear-gradient(135deg, #ec4899, #22d3ee)" },
  { id: "desert-rose", name: "Desert Rose", gradient: "linear-gradient(135deg, #d97706, #9d174d)" },
  { id: "citrus-sherbert", name: "Citrus", gradient: "linear-gradient(135deg, #f59e0b, #f43f5e)" },
  { id: "hanami", name: "Hanami", gradient: "linear-gradient(135deg, #f472b6, #a78bfa)" },
  { id: "retro-rain", name: "Retro Rain", gradient: "linear-gradient(135deg, #0e7490, #10b981)" },
];

const APP_ICONS: { id: string; bg: string; label: string }[] = [
  { id: "default", bg: "#5865f2", label: "CC" },
  { id: "dark", bg: "#111214", label: "CC" },
  { id: "pastel", bg: "linear-gradient(135deg, #fbcfe8, #a5b4fc)", label: "CC" },
  { id: "cyber", bg: "linear-gradient(135deg, #ec4899, #06b6d4)", label: "CC" },
  { id: "emerald", bg: "linear-gradient(135deg, #10b981, #047857)", label: "CC" },
  { id: "sunset", bg: "linear-gradient(135deg, #f97316, #db2777)", label: "CC" },
  { id: "gold", bg: "linear-gradient(135deg, #facc15, #b45309)", label: "CC" },
  { id: "oled", bg: "#000000", label: "CC" },
  { id: "cherry", bg: "linear-gradient(135deg, #f472b6, #be123c)", label: "CC" },
  { id: "galaxy", bg: "linear-gradient(135deg, #312e81, #9333ea)", label: "CC" },
  { id: "mint", bg: "linear-gradient(135deg, #34d399, #3b82f6)", label: "CC" },
  { id: "arctic", bg: "linear-gradient(135deg, #e0f2fe, #60a5fa)", label: "CC" },
];

interface SettingsModalProps {
  initialTab: string;
  userId: string;
  deviceId: string;
  profile: UserProfile;
  config: AppConfig;
  spaces: Space[];
  soundboardClips?: SoundboardClip[];
  micLevelDb?: number;
  blobRevisions?: Record<string, number>;
  activeTheme: ThemeId;
  compactMode: boolean;
  onClose: () => void;
  onChangeTheme: (t: ThemeId) => void;
  onToggleCompact: () => void;
  onSaveProfile: (p: UserProfile) => Promise<void>;
  onSaveSpaceMemberProfile: (spaceId: string, mp: SpaceMemberProfile) => Promise<void>;
  onSaveConfig: (c: AppConfig) => Promise<void>;
  onToast: (msg: string) => void;
}

export const SettingsModal: React.FC<SettingsModalProps> = ({
  initialTab,
  userId,
  deviceId,
  profile,
  config,
  spaces,
  soundboardClips = [],
  micLevelDb = -90,
  blobRevisions,
  activeTheme,
  compactMode,
  onClose,
  onChangeTheme,
  onToggleCompact,
  onSaveProfile,
  onSaveSpaceMemberProfile,
  onSaveConfig,
  onToast,
}) => {
  const [tab, setTab] = useState(initialTab || "appearance");
  const [navSearch, setNavSearch] = useState("");
  const [appIcon, setAppIcon] = useState("default");
  const [peTab, setPeTab] = useState<"board" | "activity" | "wishlist">("board");
  const [profileScope, setProfileScope] = useState("main");
  const [draftProfile, setDraftProfile] = useState<UserProfile>(profile);
  const [embedsOn, setEmbedsOn] = useState(true);
  const [reactionsOn, setReactionsOn] = useState(true);
  const [splitThreads, setSplitThreads] = useState(true);
  const [audioDevices, setAudioDevices] = useState<AudioDevicesList>({ inputs: [], outputs: [] });
  const [cameras, setCameras] = useState<CameraDeviceInfo[]>([]);
  const [micTesting, setMicTesting] = useState(false);
  const [camPreviewOn, setCamPreviewOn] = useState(false);
  const [camError, setCamError] = useState<string | null>(null);
  const [entranceScope, setEntranceScope] = useState<string>("global");
  const [simMicDb, setSimMicDb] = useState<number>(-64);

  const guilds = spaces.filter((s) => !s.is_dm);

  useEffect(() => {
    if (tab !== "voice") {
      if (micTesting) {
        setMicTesting(false);
        void apiSetMicTest(false);
      }
      if (camPreviewOn) {
        setCamPreviewOn(false);
        void apiStopCamera();
      }
      return;
    }
    void apiListAudioDevices().then(setAudioDevices);
    void apiListCameras().then(setCameras);
  }, [tab]);

  useEffect(() => {
    return () => {
      void apiSetMicTest(false);
    };
  }, []);

  // Gentle animated mic meter preview when testing inside !isTauri() browser preview
  useEffect(() => {
    if (!micTesting || isTauri()) return;
    const id = window.setInterval(() => {
      setSimMicDb(-56 + Math.random() * 44);
    }, 90);
    return () => window.clearInterval(id);
  }, [micTesting]);

  const displayedMicDb = isTauri() ? micLevelDb : micTesting ? simMicDb : -90;
  const meterPct = Math.max(0, Math.min(100, ((displayedMicDb + 75) / 75) * 100));
  const vadPct = Math.max(0, Math.min(100, ((config.audio.vad_threshold_db + 75) / 75) * 100));

  const toggleGame = async (name: string) => {
    const next: AppConfig = {
      ...config,
      registered_games: config.registered_games.map((g) =>
        g.name === name ? { ...g, enabled: !g.enabled } : g
      ),
    };
    await onSaveConfig(next);
  };

  const navItems: { id: string; label: string; icon: React.ReactNode; cat: string }[] = [
    { id: "account", label: "Account", icon: <User size={16} />, cat: "User" },
    { id: "voice", label: "Voice & Video", icon: <Mic size={16} />, cat: "Experience" },
    { id: "appearance", label: "Appearance", icon: <Palette size={16} />, cat: "Experience" },
    { id: "keybinds", label: "Keybinds", icon: <Keyboard size={16} />, cat: "Experience" },
    { id: "games", label: "Registered Games", icon: <Gamepad2 size={16} />, cat: "Games & Apps" },
    { id: "storage", label: "Storage & Cache", icon: <HardDrive size={16} />, cat: "System" },
  ];

  const visibleNav = navItems.filter((n) =>
    n.label.toLowerCase().includes(navSearch.trim().toLowerCase())
  );

  const renderCheck = () => (
    <motion.span
      className="swatch-check"
      initial={{ scale: 0.5, opacity: 0 }}
      animate={{ scale: 1, opacity: 1, transition: SPRING_POP }}
    >
      <Check size={12} />
    </motion.span>
  );

  const renderProfileEditor = () => {
    const effectCls = profileEffectClass(draftProfile.profile_effect);
    return (
      <motion.div
        key="profile"
        className="profile-editor-3col"
        initial={{ opacity: 0, y: 10 }}
        animate={{ opacity: 1, y: 0, transition: { duration: 0.22, ease: EASE_FLUID } }}
        exit={{ opacity: 0, y: -6, transition: { duration: 0.14 } }}
      >
        {/* Left Editor Column */}
        <div className="pe-col left">
          <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
            <span className="section-kicker">Profile Scope</span>
            <select
              className="field-input"
              value={profileScope}
              onChange={(e) => setProfileScope(e.target.value)}
            >
              <option value="main">Main Profile</option>
              {guilds.map((g) => (
                <option key={g.id} value={g.id}>
                  Server: {g.name}
                </option>
              ))}
            </select>
          </div>

          <div className="profile-card-section">
            <span className="section-kicker">Display Name</span>
            <input
              className="field-input"
              value={draftProfile.display_name}
              onChange={(e) => setDraftProfile({ ...draftProfile, display_name: e.target.value })}
            />
            <span className="section-kicker" style={{ marginTop: 4 }}>Display Name Style</span>
            <div className="style-pill-grid">
              {DISPLAY_NAME_STYLES.map((st) => {
                const active = (draftProfile.display_name_style ?? "default") === st.id;
                return (
                  <button
                    key={st.id}
                    className={`style-pill${active ? " active" : ""}`}
                    onClick={() => setDraftProfile({ ...draftProfile, display_name_style: st.id === "default" ? null : st.id })}
                  >
                    <span className={displayNameClass(st.id)}>{st.label}</span>
                  </button>
                );
              })}
            </div>
          </div>

          <div className="profile-card-section">
            <span className="section-kicker">Avatar Decoration</span>
            <div className="style-pill-grid">
              {AVATAR_DECORATIONS.map((dec) => {
                const active = (draftProfile.avatar_decoration ?? "none") === dec.id;
                return (
                  <button
                    key={dec.id}
                    className={`style-pill${active ? " active" : ""}`}
                    onClick={() => setDraftProfile({ ...draftProfile, avatar_decoration: dec.id === "none" ? null : dec.id })}
                  >
                    {dec.preview && (
                      <span style={{ width: 11, height: 11, borderRadius: "50%", background: dec.preview, flexShrink: 0 }} />
                    )}
                    <span>{dec.label}</span>
                  </button>
                );
              })}
            </div>
          </div>

          <div className="profile-card-section">
            <span className="section-kicker">Profile Frame</span>
            <div className="style-pill-grid">
              {PROFILE_FRAMES.map((fr) => {
                const active = (draftProfile.profile_frame ?? "none") === fr.id;
                return (
                  <button
                    key={fr.id}
                    className={`style-pill${active ? " active" : ""}`}
                    onClick={() => setDraftProfile({ ...draftProfile, profile_frame: fr.id === "none" ? null : fr.id })}
                  >
                    {fr.label}
                  </button>
                );
              })}
            </div>
          </div>

          <div className="profile-card-section">
            <span className="section-kicker">Profile Effect</span>
            <div className="style-pill-grid">
              {PROFILE_EFFECTS.map((ef) => {
                const active = (draftProfile.profile_effect ?? "none") === ef.id;
                return (
                  <button
                    key={ef.id}
                    className={`style-pill${active ? " active" : ""}`}
                    onClick={() => setDraftProfile({ ...draftProfile, profile_effect: ef.id === "none" ? null : ef.id })}
                  >
                    {ef.label}
                  </button>
                );
              })}
            </div>
          </div>

          <div className="profile-card-section">
            <span className="section-kicker">Thought Bubble Status</span>
            <input
              className="field-input"
              placeholder="What's on your mind?"
              value={draftProfile.custom_status_text}
              onChange={(e) => setDraftProfile({ ...draftProfile, custom_status_text: e.target.value })}
            />
          </div>

          <div className="profile-card-section">
            <span className="section-kicker">Typing Indicator</span>
            <div className="style-pill-grid">
              {TYPING_STYLES.map((ts) => {
                const active = (draftProfile.typing_style ?? "dots") === ts.id;
                return (
                  <button
                    key={ts.id}
                    className={`style-pill${active ? " active" : ""}`}
                    onClick={() => setDraftProfile({ ...draftProfile, typing_style: ts.id })}
                  >
                    {ts.label}
                  </button>
                );
              })}
            </div>
            <input
              className="field-input"
              style={{ marginTop: 4 }}
              placeholder="Custom typing text (e.g. Cooking…)"
              value={draftProfile.custom_typing_text ?? ""}
              onChange={(e) => setDraftProfile({ ...draftProfile, custom_typing_text: e.target.value || null })}
            />
          </div>

          <div className="profile-card-section">
            <span className="section-kicker">Avatar & Banner (PNG / GIF / WebP / APNG)</span>
            <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
              <button
                className="btn-secondary"
                style={{ fontSize: 12, padding: "6px 10px", display: "inline-flex", alignItems: "center", gap: 5 }}
                onClick={async () => {
                  const picked = await apiPickFiles(false, "image");
                  if (picked[0]) {
                    setDraftProfile({
                      ...draftProfile,
                      avatar_blob: picked[0].hash,
                      avatar_mime: picked[0].mime,
                    });
                    onToast(`Staged avatar: ${picked[0].filename}`);
                  }
                }}
              >
                <Upload size={13} /> Change Avatar
              </button>
              {draftProfile.avatar_blob && (
                <button
                  className="btn-secondary"
                  style={{ fontSize: 12, padding: "6px 8px" }}
                  onClick={() => setDraftProfile({ ...draftProfile, avatar_blob: null, avatar_mime: null })}
                >
                  Remove
                </button>
              )}
              <button
                className="btn-secondary"
                style={{ fontSize: 12, padding: "6px 10px", display: "inline-flex", alignItems: "center", gap: 5 }}
                onClick={async () => {
                  const picked = await apiPickFiles(false, "image");
                  if (picked[0]) {
                    setDraftProfile({ ...draftProfile, banner_blob: picked[0].hash });
                    onToast(`Staged banner: ${picked[0].filename}`);
                  }
                }}
              >
                <Upload size={13} /> Change Banner
              </button>
              {draftProfile.banner_blob && (
                <button
                  className="btn-secondary"
                  style={{ fontSize: 12, padding: "6px 8px" }}
                  onClick={() => setDraftProfile({ ...draftProfile, banner_blob: null })}
                >
                  Remove
                </button>
              )}
            </div>
          </div>

          <div className="profile-card-section">
            <span className="section-kicker">Theme & Banner Colours</span>
            <div style={{ display: "flex", gap: 10, alignItems: "center", flexWrap: "wrap" }}>
              <label className="color-swatch-trigger" title="Banner color">
                <span className="color-swatch-dot" style={{ background: draftProfile.banner_color || "#5865f2" }} />
                <span>Banner</span>
                <Pipette size={11} color="var(--text-muted)" />
                <input
                  type="color"
                  value={draftProfile.banner_color || "#5865f2"}
                  onChange={(e) => setDraftProfile({ ...draftProfile, banner_color: e.target.value })}
                />
              </label>
              <label className="color-swatch-trigger" title="Primary color">
                <span className="color-swatch-dot" style={{ background: draftProfile.accent_primary || "#5865f2" }} />
                <span>Primary</span>
                <Pipette size={11} color="var(--text-muted)" />
                <input
                  type="color"
                  value={draftProfile.accent_primary || "#5865f2"}
                  onChange={(e) => setDraftProfile({ ...draftProfile, accent_primary: e.target.value })}
                />
              </label>
              <label className="color-swatch-trigger" title="Accent color">
                <span className="color-swatch-dot" style={{ background: draftProfile.accent_secondary || "#eb459e" }} />
                <span>Accent</span>
                <Pipette size={11} color="var(--text-muted)" />
                <input
                  type="color"
                  value={draftProfile.accent_secondary || "#eb459e"}
                  onChange={(e) => setDraftProfile({ ...draftProfile, accent_secondary: e.target.value })}
                />
              </label>
            </div>
          </div>

          <div className="profile-card-section">
            <span className="section-kicker">Bio</span>
            <textarea
              className="field-textarea"
              value={draftProfile.bio}
              onChange={(e) => setDraftProfile({ ...draftProfile, bio: e.target.value })}
            />
          </div>

          <button
            className="btn-brand"
            onClick={async () => {
              if (profileScope === "main") {
                await onSaveProfile(draftProfile);
                onToast("Profile saved & synced via Ed25519!");
              } else {
                await onSaveSpaceMemberProfile(profileScope, {
                  nickname: draftProfile.display_name.trim() || null,
                  avatar_blob: draftProfile.avatar_blob,
                  banner_blob: draftProfile.banner_blob,
                  bio: draftProfile.bio.trim() || null,
                  avatar_decoration: draftProfile.avatar_decoration,
                  profile_frame: draftProfile.profile_frame,
                  updated_at_ms: Date.now(),
                });
                onToast("Per-server profile saved & synced!");
              }
            }}
          >
            Save Changes
          </button>
        </div>

        {/* Middle Live Profile Card */}
        <div className="pe-col center">
          <div
            className={`pe-preview-card ${profileFrameClass(draftProfile.profile_frame)}`}
            style={{
              position: "relative",
              backgroundImage: `linear-gradient(180deg, ${draftProfile.accent_primary}28, ${draftProfile.accent_secondary}16 62%, var(--bg-floating))`,
            }}
          >
            {effectCls && <span className={effectCls} aria-hidden="true" />}
            <div
              style={{
                height: 100,
                background: draftProfile.banner_color || "var(--brand)",
                overflow: "hidden",
              }}
            >
              {draftProfile.banner_blob && (
                <img
                  src={blobUrl(draftProfile.banner_blob, blobRevisions?.[draftProfile.banner_blob]) ?? undefined}
                  alt="Banner preview"
                  style={{ width: "100%", height: "100%", objectFit: "cover" }}
                />
              )}
            </div>
            <div className="popout-avatar-row" style={{ marginTop: -44 }}>
              <Avatar
                name={draftProfile.display_name}
                seed={draftProfile.user_id}
                blobHash={draftProfile.avatar_blob}
                blobRev={draftProfile.avatar_blob ? blobRevisions?.[draftProfile.avatar_blob] : undefined}
                size={84}
                status={draftProfile.presence}
                borderColor="var(--bg-floating)"
                decoration={draftProfile.avatar_decoration}
              />
              {draftProfile.custom_status_text && (
                <div className="thought-bubble">“{draftProfile.custom_status_text}”</div>
              )}
            </div>
            <div style={{ padding: "0 16px 18px", display: "flex", flexDirection: "column", gap: 10 }}>
              <div>
                <div style={{ fontSize: 22, fontWeight: 800 }}>
                  <span className={displayNameClass(draftProfile.display_name_style)}>
                    {draftProfile.display_name}
                  </span>
                </div>
                <div style={{ fontSize: 13, color: "var(--text-secondary)", display: "flex", alignItems: "center", gap: 6, marginTop: 2 }}>
                  <span>{draftProfile.handle}</span>
                  {draftProfile.pronouns && <span>· {draftProfile.pronouns}</span>}
                  {draftProfile.guild_tag && <span className="guild-tag-pill">{draftProfile.guild_tag}</span>}
                </div>
                <div className="badges-pill" style={{ marginTop: 8 }}>
                  <span>⚔️</span>
                  <span>🎮</span>
                  <span>🖥️</span>
                  <span>⚡</span>
                  <span>🛡️</span>
                  <span style={{ color: "var(--text-muted)", fontWeight: 700 }}>+1</span>
                </div>
              </div>

              <div style={{ display: "flex", gap: 8 }}>
                <button className="btn-brand" style={{ flex: 1 }}>
                  Message
                </button>
                <button className="btn-secondary">•••</button>
              </div>

              <div>
                <div className="section-kicker" style={{ marginBottom: 4 }}>Bio</div>
                <div style={{ fontSize: 13, color: "var(--text-secondary)", lineHeight: 1.45, whiteSpace: "pre-wrap" }}>
                  {draftProfile.bio || "Add a bio to tell peers about yourself."}
                </div>
              </div>

              <div>
                <div className="section-kicker" style={{ marginBottom: 4 }}>Member Since</div>
                <div style={{ fontSize: 13, color: "var(--text-secondary)" }}>27 Dec 2021</div>
              </div>

              <div>
                <div className="section-kicker" style={{ marginBottom: 6 }}>Connections</div>
                <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
                  {config.profile_widgets.connections.map((c) => (
                    <div key={c.service} style={{ display: "flex", alignItems: "center", gap: 8, fontSize: 13 }}>
                      <span style={{ width: 20, height: 20, borderRadius: "50%", background: "var(--bg-elevated)", display: "inline-flex", alignItems: "center", justifyContent: "center", fontSize: 10, fontWeight: 800 }}>
                        {c.service[0]}
                      </span>
                      <span>{c.label}</span>
                      <span style={{ color: "var(--text-muted)", fontSize: 11 }}>↗</span>
                    </div>
                  ))}
                </div>
              </div>
            </div>
          </div>
        </div>

        {/* Right Board / Activity / Wishlist Widgets */}
        <div className="pe-col right">
          <div className="pe-tab-bar">
            {(["board", "activity", "wishlist"] as const).map((t) => (
              <button
                key={t}
                className={`pe-tab${peTab === t ? " active" : ""}`}
                style={{ position: "relative" }}
                onClick={() => setPeTab(t)}
              >
                {t[0].toUpperCase() + t.slice(1)}
                {peTab === t && (
                  <motion.span
                    layoutId="pe-tab-underline"
                    className="pe-tab-underline"
                    transition={SPRING_GLIDE}
                  />
                )}
              </button>
            ))}
          </div>

          <AnimatePresence mode="wait">
            <motion.div
              key={peTab}
              initial={{ opacity: 0, y: 8 }}
              animate={{ opacity: 1, y: 0, transition: { duration: 0.18, ease: EASE_FLUID } }}
              exit={{ opacity: 0, y: -5, transition: { duration: 0.11 } }}
              style={{ display: "flex", flexDirection: "column", gap: 14 }}
            >
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
                <strong style={{ fontSize: 15 }}>Your Widgets</strong>
                <button
                  className="btn-secondary"
                  style={{ display: "inline-flex", alignItems: "center", gap: 5, fontSize: 12 }}
                  onClick={() => onToast("Custom profile widgets save to config.toml!")}
                >
                  <Plus size={14} /> Add Widget
                </button>
              </div>

              <div className="pe-widget-card">
                <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
                  <div>
                    <div style={{ fontWeight: 700 }}>Games I Like</div>
                    <div style={{ fontSize: 12, color: "var(--text-muted)" }}>Add up to 20 games</div>
                  </div>
                  <Plus size={16} color="var(--text-muted)" />
                </div>
                <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
                  {config.profile_widgets.liked_games.map((g, i) => (
                    <div
                      key={g}
                      style={{
                        width: 74,
                        height: 92,
                        borderRadius: 8,
                        background: ["#eab308", "#16a34a", "#dc2626"][i % 3],
                        color: i === 0 ? "#000" : "#fff",
                        fontWeight: 800,
                        fontSize: 10.5,
                        padding: 8,
                        display: "flex",
                        alignItems: "flex-end",
                        flexShrink: 0,
                        overflow: "hidden",
                      }}
                    >
                      {g}
                    </div>
                  ))}
                </div>
              </div>

              <div className="pe-widget-card">
                <div style={{ fontWeight: 700 }}>Favourite Game</div>
                <div style={{ display: "flex", gap: 12, alignItems: "center" }}>
                  <div style={{ width: 64, height: 80, borderRadius: 8, background: "linear-gradient(135deg, #22c55e, #15803d)", color: "#fff", fontWeight: 800, fontSize: 11, padding: 8, display: "flex", alignItems: "flex-end" }}>
                    {config.profile_widgets.favourite_game ?? "Minecraft"}
                  </div>
                  <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
                    <div style={{ fontWeight: 700, fontSize: 15 }}>
                      {config.profile_widgets.favourite_game ?? "Minecraft"}
                    </div>
                    <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
                      {config.profile_widgets.favourite_tags.map((tag) => (
                        <span key={tag} className="tag-chip">{tag}</span>
                      ))}
                    </div>
                  </div>
                </div>
              </div>
            </motion.div>
          </AnimatePresence>
        </div>
      </motion.div>
    );
  };

  return (
    <motion.div
      key="settings-backdrop"
      className="modal-backdrop"
      initial={{ opacity: 0 }}
      animate={{ opacity: 1, transition: { duration: 0.2, ease: EASE_FLUID } }}
      exit={{ opacity: 0, transition: TRANSITION_EXIT }}
      onClick={onClose}
    >
      <motion.div
        key="settings-card"
        className="settings-modal"
        role="dialog"
        aria-label="User Settings"
        initial={{ opacity: 0, scale: 0.95, y: 12 }}
        animate={{ opacity: 1, scale: 1, y: 0, transition: { duration: 0.24, ease: EASE_FLUID } }}
        exit={{ opacity: 0, scale: 0.96, y: 8, transition: TRANSITION_EXIT }}
        onClick={(e) => e.stopPropagation()}
      >
        <aside className="settings-nav">
          <button
            className="settings-profile-mini"
            onClick={() => setTab("profile")}
          >
            <Avatar
              name={profile.display_name}
              seed={profile.user_id}
              blobHash={profile.avatar_blob}
              size={36}
              status={profile.presence}
              borderColor="var(--bg-elevated)"
              decoration={profile.avatar_decoration}
            />
            <div style={{ minWidth: 0, flex: 1 }}>
              <div style={{ fontWeight: 700, fontSize: 13.5, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                <span className={displayNameClass(profile.display_name_style)}>
                  {profile.display_name}
                </span>
              </div>
              <div style={{ fontSize: 11.5, color: "var(--text-muted)", display: "flex", alignItems: "center", gap: 4 }}>
                Edit Profiles <Pencil size={10} />
              </div>
            </div>
          </button>

          <div className="settings-search">
            <Search size={13} color="var(--text-muted)" />
            <input
              placeholder="Search"
              value={navSearch}
              onChange={(e) => setNavSearch(e.target.value)}
            />
          </div>

          {["User", "Experience", "Games & Apps", "System"].map((cat) => {
            const group = visibleNav.filter((n) => n.cat === cat);
            if (group.length === 0) return null;
            return (
              <div key={cat}>
                <div className="settings-cat">{cat}</div>
                {group.map((n) => (
                  <React.Fragment key={n.id}>
                    <button
                      className={`settings-nav-item${tab === n.id ? " active" : ""}`}
                      style={{ position: "relative" }}
                      onClick={() => setTab(n.id)}
                    >
                      {tab === n.id && (
                        <motion.span
                          layoutId="settings-nav-active-bg"
                          className="row-active-pill"
                          transition={SPRING_GLIDE}
                        />
                      )}
                      <span style={{ position: "relative", zIndex: 1, display: "flex" }}>{n.icon}</span>
                      <span style={{ position: "relative", zIndex: 1 }}>{n.label}</span>
                    </button>
                    {n.id === "appearance" && tab === "appearance" && (
                      <div className="settings-tree-sub">
                        <span className="settings-tree-btn active">Theme</span>
                        <span className="settings-tree-btn">App Icon</span>
                        <span className="settings-tree-btn">Messages</span>
                      </div>
                    )}
                  </React.Fragment>
                ))}
              </div>
            );
          })}
        </aside>

        <section className="settings-main">
          <div className="settings-topbar">
            <span>
              {tab === "profile"
                ? "Edit Profiles"
                : navItems.find((n) => n.id === tab)?.label ?? "Settings"}
            </span>
            <button className="titlebar-btn" onClick={onClose} title="Close (Esc)">
              <X size={18} />
            </button>
          </div>

          <AnimatePresence mode="wait">
            {tab === "profile" ? (
              renderProfileEditor()
            ) : (
              <motion.div
                key={tab}
                className="settings-scroll"
                initial={{ opacity: 0, y: 10 }}
                animate={{ opacity: 1, y: 0, transition: { duration: 0.21, ease: EASE_FLUID } }}
                exit={{ opacity: 0, y: -6, transition: { duration: 0.12 } }}
              >
                {tab === "appearance" && (
                  <>
                    <div>
                      <h2 style={{ margin: "0 0 14px", fontSize: 18 }}>Theme</h2>
                      <div style={{ display: "flex", gap: 36, flexWrap: "wrap", alignItems: "flex-start", marginBottom: 18 }}>
                        <div>
                          <div className="section-kicker" style={{ marginBottom: 8 }}>Light</div>
                          <button
                            className={`theme-swatch${activeTheme === "light" ? " active" : ""}`}
                            title="Light"
                            aria-label="Light theme"
                            style={{ background: "#ffffff" }}
                            onClick={() => onChangeTheme("light")}
                          >
                            {activeTheme === "light" && renderCheck()}
                          </button>
                        </div>
                        <div>
                          <div className="section-kicker" style={{ marginBottom: 8 }}>Dark</div>
                          <div className="theme-swatch-row">
                            {DARK_BASE_THEMES.map((sw) => (
                              <button
                                key={sw.id}
                                className={`theme-swatch${activeTheme === sw.id ? " active" : ""}`}
                                title={sw.label}
                                aria-label={`${sw.label} theme`}
                                style={{ background: sw.color }}
                                onClick={() => onChangeTheme(sw.id)}
                              >
                                {activeTheme === sw.id && renderCheck()}
                              </button>
                            ))}
                          </div>
                        </div>
                      </div>

                      <div className="section-kicker" style={{ marginBottom: 8 }}>Colour</div>
                      <div className="swatch-grid">
                        {COLOUR_THEMES.map((ct) => (
                          <button
                            key={ct.id}
                            className={`theme-swatch${activeTheme === ct.id ? " active" : ""}`}
                            title={ct.name}
                            aria-label={`${ct.name} theme`}
                            style={{ background: ct.gradient, width: "100%", height: 46 }}
                            onClick={() => onChangeTheme(ct.id)}
                          >
                            {activeTheme === ct.id && renderCheck()}
                          </button>
                        ))}
                      </div>
                    </div>

                    <div>
                      <h2 style={{ margin: "0 0 6px", fontSize: 18 }}>App Icon</h2>
                      <div style={{ fontSize: 12.5, color: "var(--text-muted)", marginBottom: 12 }}>
                        Choose your desktop and taskbar app icon.
                      </div>
                      <div className="swatch-grid">
                        {APP_ICONS.map((ic) => (
                          <button
                            key={ic.id}
                            className={`app-icon-tile${appIcon === ic.id ? " active" : ""}`}
                            style={{ background: ic.bg }}
                            onClick={() => {
                              setAppIcon(ic.id);
                              onToast(`Switched app icon to "${ic.id}"`);
                            }}
                          >
                            <MessageSquare size={20} fill="rgba(255,255,255,0.22)" />
                            {appIcon === ic.id && renderCheck()}
                          </button>
                        ))}
                      </div>
                    </div>

                    <div>
                      <h2 style={{ margin: "0 0 6px", fontSize: 18 }}>Messages</h2>
                      <div className="settings-row">
                        <div>
                          <div style={{ fontWeight: 600 }}>Compact Message Display</div>
                          <div style={{ fontSize: 12.5, color: "var(--text-muted)" }}>Fit more messages on screen without avatars</div>
                        </div>
                        <button className={`toggle-switch${compactMode ? " on" : ""}`} onClick={onToggleCompact} />
                      </div>
                      <div className="settings-row">
                        <div>
                          <div style={{ fontWeight: 600 }}>Show embeds and link previews</div>
                          <div style={{ fontSize: 12.5, color: "var(--text-muted)" }}>Render rich local previews for shared links</div>
                        </div>
                        <button className={`toggle-switch${embedsOn ? " on" : ""}`} onClick={() => setEmbedsOn((v) => !v)} />
                      </div>
                      <div className="settings-row">
                        <div>
                          <div style={{ fontWeight: 600 }}>Show emoji reactions & super reactions</div>
                        </div>
                        <button className={`toggle-switch${reactionsOn ? " on" : ""}`} onClick={() => setReactionsOn((v) => !v)} />
                      </div>
                      <div className="settings-row">
                        <div>
                          <div style={{ fontWeight: 600 }}>Open threads in split view</div>
                        </div>
                        <button className={`toggle-switch${splitThreads ? " on" : ""}`} onClick={() => setSplitThreads((v) => !v)} />
                      </div>
                    </div>
                  </>
                )}

                {tab === "account" && (
                  <>
                    <h2 style={{ margin: 0, fontSize: 18 }}>Cryptographic Identity (Zero Servers)</h2>
                    <div className="pe-widget-card">
                      <div className="settings-row">
                        <div>
                          <div style={{ fontWeight: 600 }}>Display Name</div>
                          <div style={{ fontSize: 13, color: "var(--text-secondary)" }}>{profile.display_name}</div>
                        </div>
                        <button className="btn-secondary" onClick={() => setTab("profile")}>Edit</button>
                      </div>
                      <div className="settings-row">
                        <div>
                          <div style={{ fontWeight: 600 }}>Ed25519 User ID</div>
                          <div style={{ fontSize: 12, color: "var(--text-muted)", fontFamily: "var(--font-mono)", wordBreak: "break-all" }}>
                            {userId}
                          </div>
                        </div>
                        <button className="btn-secondary" onClick={() => { navigator.clipboard?.writeText(userId); onToast("Copied User ID"); }}>
                          Copy
                        </button>
                      </div>
                      <div className="settings-row" style={{ borderBottom: "none" }}>
                        <div>
                          <div style={{ fontWeight: 600 }}>Device Subkey ID</div>
                          <div style={{ fontSize: 12, color: "var(--text-muted)", fontFamily: "var(--font-mono)", wordBreak: "break-all" }}>
                            {deviceId}
                          </div>
                        </div>
                        <Shield size={18} color="var(--green)" />
                      </div>
                    </div>
                  </>
                )}

                {tab === "voice" && (
                  <>
                    <h2 style={{ margin: 0, fontSize: 18 }}>Voice & Video</h2>
                    <div className="pe-widget-card">
                      <div className="voice-device-grid">
                        <label className="p3-field">
                          <span className="section-kicker">Input Device</span>
                          <select
                            className="field-input"
                            value={config.audio.input_device ?? ""}
                            onChange={(e) =>
                              void onSaveConfig({
                                ...config,
                                audio: { ...config.audio, input_device: e.target.value || null },
                              })
                            }
                          >
                            <option value="">System Default</option>
                            {audioDevices.inputs.map((d) => (
                              <option key={d.id} value={d.name}>{d.name}</option>
                            ))}
                          </select>
                        </label>
                        <label className="p3-field">
                          <span className="section-kicker">Output Device</span>
                          <select
                            className="field-input"
                            value={config.audio.output_device ?? ""}
                            onChange={(e) =>
                              void onSaveConfig({
                                ...config,
                                audio: { ...config.audio, output_device: e.target.value || null },
                              })
                            }
                          >
                            <option value="">System Default</option>
                            {audioDevices.outputs.map((d) => (
                              <option key={d.id} value={d.name}>{d.name}</option>
                            ))}
                          </select>
                        </label>
                      </div>

                      <div className="voice-device-grid" style={{ marginTop: 10 }}>
                        <label className="p3-field">
                          <span className="section-kicker">Input Volume — {Math.round(config.audio.input_volume * 100)}%</span>
                          <input
                            type="range"
                            min={0}
                            max={2}
                            step={0.05}
                            value={config.audio.input_volume}
                            onChange={(e) =>
                              void onSaveConfig({
                                ...config,
                                audio: { ...config.audio, input_volume: Number(e.target.value) },
                              })
                            }
                            style={{ accentColor: "var(--brand)" }}
                          />
                        </label>
                        <label className="p3-field">
                          <span className="section-kicker">Output Volume — {Math.round(config.audio.output_volume * 100)}%</span>
                          <input
                            type="range"
                            min={0}
                            max={2}
                            step={0.05}
                            value={config.audio.output_volume}
                            onChange={(e) =>
                              void onSaveConfig({
                                ...config,
                                audio: { ...config.audio, output_volume: Number(e.target.value) },
                              })
                            }
                            style={{ accentColor: "var(--brand)" }}
                          />
                        </label>
                      </div>

                      <div style={{ marginTop: 12 }}>
                        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 6 }}>
                          <span className="section-kicker">Mic Test & Input Sensitivity ({config.audio.vad_threshold_db} dB)</span>
                          <button
                            className={micTesting ? "btn-danger" : "btn-brand"}
                            style={{ padding: "5px 12px", fontSize: 12 }}
                            onClick={() => {
                              const next = !micTesting;
                              setMicTesting(next);
                              void apiSetMicTest(next);
                            }}
                          >
                            {micTesting ? "Stop Testing" : "Let's Check"}
                          </button>
                        </div>
                        <div className="mic-meter-track">
                          <div
                            className={`mic-meter-fill${displayedMicDb >= config.audio.vad_threshold_db ? " active" : ""}`}
                            style={{ width: `${meterPct}%` }}
                          />
                          <div className="mic-meter-thresh" style={{ left: `${vadPct}%` }} />
                        </div>
                        <input
                          type="range"
                          min={-75}
                          max={0}
                          step={1}
                          value={config.audio.vad_threshold_db}
                          onChange={(e) =>
                            void onSaveConfig({
                              ...config,
                              audio: { ...config.audio, vad_threshold_db: Number(e.target.value) },
                            })
                          }
                          style={{ width: "100%", marginTop: 6, accentColor: "var(--brand)" }}
                        />
                      </div>

                      <div className="settings-row">
                        <div>
                          <div style={{ fontWeight: 600 }}>Input Mode</div>
                          <div style={{ fontSize: 12.5, color: "var(--text-muted)" }}>
                            Switch between automatic Voice Activity and Push to Talk ({config.keybinds?.push_to_talk ?? "Mouse4"})
                          </div>
                        </div>
                        <div className="ss-pill-group">
                          <button
                            type="button"
                            className={`ss-pill${!config.audio.push_to_talk ? " active" : ""}`}
                            onClick={() =>
                              void onSaveConfig({
                                ...config,
                                audio: { ...config.audio, push_to_talk: false },
                              })
                            }
                          >
                            Voice Activity
                          </button>
                          <button
                            type="button"
                            className={`ss-pill${config.audio.push_to_talk ? " active" : ""}`}
                            onClick={() =>
                              void onSaveConfig({
                                ...config,
                                audio: { ...config.audio, push_to_talk: true },
                              })
                            }
                          >
                            Push to Talk
                          </button>
                        </div>
                      </div>

                      <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginTop: 10 }}>
                        <strong>Opus Voice Bitrate</strong>
                        <span className="voice-bitrate-tag">{config.audio.opus_bitrate_kbps} kbps Stereo</span>
                      </div>
                      <input
                        type="range"
                        min={64}
                        max={384}
                        step={32}
                        value={config.audio.opus_bitrate_kbps}
                        onChange={(e) =>
                          void onSaveConfig({
                            ...config,
                            audio: { ...config.audio, opus_bitrate_kbps: Number(e.target.value) },
                          })
                        }
                        style={{ width: "100%", accentColor: "var(--brand)" }}
                      />

                      <div className="settings-row">
                        <div>
                          <div style={{ fontWeight: 600 }}>Personalized Entrance Sound</div>
                          <div style={{ fontSize: 12.5, color: "var(--text-muted)" }}>
                            Auto-plays when you join voice (global or per-server override)
                          </div>
                        </div>
                        <div style={{ display: "flex", gap: 6, alignItems: "center", flexWrap: "wrap" }}>
                          <select
                            className="field-input"
                            style={{ width: 130 }}
                            value={entranceScope}
                            onChange={(e) => setEntranceScope(e.target.value)}
                          >
                            <option value="global">Global</option>
                            {guilds.map((g) => (
                              <option key={g.id} value={g.id}>{g.name}</option>
                            ))}
                          </select>
                          <select
                            className="field-input"
                            style={{ width: 145 }}
                            value={
                              entranceScope === "global"
                                ? config.audio.entrance_sound ?? "none"
                                : config.audio.server_entrance_sounds?.[entranceScope] ?? "none"
                            }
                            onChange={(e) => {
                              const val = e.target.value;
                              if (entranceScope === "global") {
                                void onSaveConfig({
                                  ...config,
                                  audio: { ...config.audio, entrance_sound: val === "none" ? null : val },
                                });
                              } else {
                                const nextMap = { ...(config.audio.server_entrance_sounds ?? {}) };
                                if (val === "none") delete nextMap[entranceScope];
                                else nextMap[entranceScope] = val;
                                void onSaveConfig({
                                  ...config,
                                  audio: { ...config.audio, server_entrance_sounds: nextMap },
                                });
                              }
                            }}
                          >
                            {ENTRANCE_SOUNDS.map((s) => (
                              <option key={s.id} value={s.id}>{s.label}</option>
                            ))}
                            {soundboardClips.map((sc) => (
                              <option key={sc.id} value={sc.id}>
                                {sc.emoji} {sc.name}
                              </option>
                            ))}
                          </select>
                          <button
                            className="btn-secondary"
                            style={{ display: "inline-flex", alignItems: "center", gap: 4, padding: "7px 10px" }}
                            onClick={() => {
                              const activeSound =
                                entranceScope === "global"
                                  ? config.audio.entrance_sound ?? "chime"
                                  : config.audio.server_entrance_sounds?.[entranceScope] ??
                                    config.audio.entrance_sound ??
                                    "chime";
                              void apiPlaySoundboardClip(activeSound, true, true);
                              onToast(`Previewing entrance sound`);
                            }}
                          >
                            <Play size={13} /> Test
                          </button>
                        </div>
                      </div>

                      <div className="settings-row">
                        <div>
                          <div style={{ fontWeight: 600 }}>RNNoise Suppression</div>
                          <div style={{ fontSize: 12.5, color: "var(--text-muted)" }}>Pure-Rust real-time noise cancellation</div>
                        </div>
                        <button
                          className={`toggle-switch${config.audio.rnnoise_enabled ? " on" : ""}`}
                          onClick={() =>
                            void onSaveConfig({
                              ...config,
                              audio: { ...config.audio, rnnoise_enabled: !config.audio.rnnoise_enabled },
                            })
                          }
                        />
                      </div>

                      <div className="settings-row" style={{ borderBottom: "none" }}>
                        <div>
                          <div style={{ fontWeight: 600 }}>Screen Share Capture Preset</div>
                          <div style={{ fontSize: 12.5, color: "var(--text-muted)" }}>Up to 4K / Source 60fps + WASAPI system audio</div>
                        </div>
                        <select
                          className="field-input"
                          style={{ width: 175 }}
                          value={`${config.video.preferred_height}p${config.video.preferred_fps}`}
                          onChange={(e) => {
                            const [h, f] = e.target.value.split("p").map(Number);
                            void onSaveConfig({
                              ...config,
                              video: { ...config.video, preferred_height: h, preferred_fps: f },
                            });
                          }}
                        >
                          <option value="2160p60">4K / Source · 60 FPS</option>
                          <option value="1440p60">1440p · 60 FPS</option>
                          <option value="1080p60">1080p · 60 FPS</option>
                          <option value="1080p30">1080p · 30 FPS</option>
                          <option value="720p60">720p · 60 FPS</option>
                        </select>
                      </div>
                    </div>

                    <div className="pe-widget-card">
                      <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 12, marginBottom: 10 }}>
                        <div>
                          <div style={{ fontWeight: 700, fontSize: 15 }}>Camera & Custom Video Background</div>
                          <div style={{ fontSize: 12.5, color: "var(--text-muted)" }}>
                            Apply blur, studio presets, or upload a custom image stored locally in BlobStore.
                          </div>
                        </div>
                        <button
                          className={camPreviewOn ? "btn-danger" : "btn-secondary"}
                          style={{ padding: "6px 12px", fontSize: 12 }}
                          onClick={async () => {
                            if (camPreviewOn) {
                              setCamPreviewOn(false);
                              await apiStopCamera();
                              return;
                            }
                            setCamError(null);
                            try {
                              await apiStartCamera(config.video.preferred_camera_index ?? 0, true);
                              setCamPreviewOn(true);
                            } catch (e) {
                              setCamError(String(e));
                            }
                          }}
                        >
                          {camPreviewOn ? "Stop Preview" : "Test Video"}
                        </button>
                      </div>

                      <div className="voice-device-grid" style={{ marginBottom: 10 }}>
                        <label className="p3-field">
                          <span className="section-kicker">Camera Device</span>
                          <select
                            className="field-input"
                            value={config.video.preferred_camera_index ?? 0}
                            onChange={(e) =>
                              void onSaveConfig({
                                ...config,
                                video: { ...config.video, preferred_camera_index: Number(e.target.value) },
                              })
                            }
                          >
                            {cameras.length === 0 && <option value={0}>No Camera Detected</option>}
                            {cameras.map((c) => (
                              <option key={c.index} value={c.index}>{c.name}</option>
                            ))}
                          </select>
                        </label>
                      </div>

                      {camError && (
                        <div className="voice-warning-banner" style={{ marginBottom: 10 }}>{camError}</div>
                      )}

                      <div className="webcam-preview-box">
                        <VideoCanvas
                          streamKey="local:camera"
                          label={camPreviewOn ? "Live Camera Preview" : "Click Test Video to preview your camera"}
                          mode="webcam"
                          bgMode={config.video.video_background || "none"}
                        />
                      </div>

                      <div className="video-bg-grid" style={{ marginTop: 10 }}>
                        {VIDEO_BACKGROUNDS.map((bg) => {
                          const active = (config.video.video_background || "none") === bg.id;
                          return (
                            <button
                              key={bg.id}
                              className={`video-bg-tile${active ? " active" : ""}`}
                              style={{ background: bg.style }}
                              onClick={async () => {
                                if (bg.id === "custom") {
                                  const picked = await apiPickFiles(false, "image");
                                  if (picked[0]) {
                                    const saved = await apiSetVideoBackground("custom", picked[0].hash);
                                    await onSaveConfig(saved);
                                    onToast(`Custom video background applied: ${picked[0].filename}`);
                                  }
                                  return;
                                }
                                const saved = await apiSetVideoBackground(bg.id, null);
                                await onSaveConfig(saved);
                              }}
                            >
                              {bg.id === "custom" && <Upload size={14} />}
                              <span>{bg.label}</span>
                              {active && renderCheck()}
                            </button>
                          );
                        })}
                      </div>
                    </div>

                    <div className="pe-widget-card">
                      <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
                        <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                          <Film size={16} color="var(--brand)" />
                          <div>
                            <div style={{ fontWeight: 700 }}>Clips</div>
                            <div style={{ fontSize: 12.5, color: "var(--text-muted)" }}>
                              Capture recent voice & stream moments with a hotkey and share directly in chat.
                            </div>
                          </div>
                        </div>
                        <button
                          className={`toggle-switch${config.video.clips_enabled ? " on" : ""}`}
                          onClick={() =>
                            void onSaveConfig({
                              ...config,
                              video: { ...config.video, clips_enabled: !config.video.clips_enabled },
                            })
                          }
                        />
                      </div>
                      <div className="settings-row" style={{ borderBottom: "none" }}>
                        <div>
                          <div style={{ fontWeight: 600 }}>Rolling Buffer Length</div>
                          <div style={{ fontSize: 12, color: "var(--text-muted)" }}>Capture hotkey: {config.keybinds?.save_clip ?? "Alt+C"}</div>
                        </div>
                        <select
                          className="field-input"
                          style={{ width: 130 }}
                          value={config.video.clip_buffer_secs}
                          onChange={(e) =>
                            void onSaveConfig({
                              ...config,
                              video: { ...config.video, clip_buffer_secs: Number(e.target.value) },
                            })
                          }
                        >
                          <option value={15}>15 seconds</option>
                          <option value={30}>30 seconds</option>
                          <option value={60}>60 seconds</option>
                        </select>
                      </div>
                    </div>
                  </>
                )}

                {tab === "games" && (
                  <>
                    <h2 style={{ margin: 0, fontSize: 18 }}>Registered Games</h2>
                    <div className="pe-widget-card">
                      {config.registered_games.map((g) => (
                        <div key={g.name} className="settings-row">
                          <div>
                            <div style={{ fontWeight: 600, display: "flex", alignItems: "center", gap: 6 }}>
                              <span>{g.name}</span>
                              {g.verified && <Check size={14} color="var(--brand)" />}
                            </div>
                            <div style={{ fontSize: 12, color: "var(--text-muted)" }}>{g.process_name}</div>
                          </div>
                          <button
                            className={`toggle-switch${g.enabled ? " on" : ""}`}
                            onClick={() => void toggleGame(g.name)}
                          />
                        </div>
                      ))}
                    </div>
                  </>
                )}

                {tab === "keybinds" && (
                  <>
                    <h2 style={{ margin: 0, fontSize: 18 }}>Keybinds</h2>
                    <div className="pe-widget-card">
                      {[
                        ["Toggle Mute", "Ctrl+Shift+M"],
                        ["Toggle Deafen", "Ctrl+Shift+D"],
                        ["Save Clip", "Alt+C"],
                        ["Quick Switcher", "Ctrl+K"],
                        ["Search Messages", "Ctrl+F"],
                        ["Push to Talk", "Mouse4"],
                      ].map(([label, keys]) => (
                        <div key={label} className="settings-row">
                          <span style={{ fontWeight: 600 }}>{label}</span>
                          <span className="tag-chip" style={{ fontFamily: "var(--font-mono)" }}>{keys}</span>
                        </div>
                      ))}
                    </div>
                  </>
                )}

                {tab === "storage" && (
                  <>
                    <h2 style={{ margin: 0, fontSize: 18 }}>Local-First Storage & Cache</h2>
                    <div className="pe-widget-card">
                      <div style={{ fontSize: 13.5, color: "var(--text-secondary)" }}>
                        All messages, guilds (200+), roles, custom expressions, and 1 GB+ resumable 256 KiB BLAKE3 chunked file transfers live locally in SQLite WAL + FTS5. Zero cloud database required.
                      </div>
                    </div>
                  </>
                )}
              </motion.div>
            )}
          </AnimatePresence>
        </section>
      </motion.div>
    </motion.div>
  );
};
