export interface StyleOption {
  id: string;
  label: string;
  preview?: string;
}

export const DISPLAY_NAME_STYLES: StyleOption[] = [
  { id: "default", label: "Default" },
  { id: "aurora-grad", label: "Aurora", preview: "linear-gradient(90deg, #38bdf8, #818cf8, #c084fc)" },
  { id: "sunset-script", label: "Sunset", preview: "linear-gradient(90deg, #fb923c, #f43f5e, #e879f9)" },
  { id: "cyber-mono", label: "Cyber Mono", preview: "linear-gradient(90deg, #22d3ee, #5865f2)" },
  { id: "serif-editorial", label: "Editorial", preview: "linear-gradient(90deg, #fde68a, #f59e0b)" },
  { id: "emerald-pulse", label: "Emerald", preview: "linear-gradient(90deg, #34d399, #2dd4bf, #38bdf8)" },
];

export const AVATAR_DECORATIONS: StyleOption[] = [
  { id: "none", label: "None" },
  { id: "aurora-ring", label: "Aurora Ring", preview: "conic-gradient(#38bdf8, #818cf8, #ec4899, #38bdf8)" },
  { id: "cyber-halo", label: "Cyber Halo", preview: "conic-gradient(#22d3ee, #e879f9, #22d3ee)" },
  { id: "sakura-bloom", label: "Sakura", preview: "conic-gradient(#f9a8d4, #f472b6, #fde2e4, #f9a8d4)" },
  { id: "ember-crown", label: "Ember", preview: "conic-gradient(#facc15, #f97316, #ef4444, #facc15)" },
  { id: "prism-orbit", label: "Prism", preview: "conic-gradient(#60a5fa, #34d399, #facc15, #f472b6, #60a5fa)" },
];

export const PROFILE_FRAMES: StyleOption[] = [
  { id: "none", label: "None" },
  { id: "midnight-glow", label: "Midnight" },
  { id: "prism-border", label: "Prism" },
  { id: "sakura-frame", label: "Sakura" },
  { id: "cyber-grid", label: "Cyber" },
  { id: "golden-laurel", label: "Gold" },
];

export const PROFILE_EFFECTS: StyleOption[] = [
  { id: "none", label: "None" },
  { id: "starfall", label: "Starfall" },
  { id: "aurora-shimmer", label: "Aurora" },
  { id: "sakura-drift", label: "Sakura Drift" },
  { id: "ember-sparks", label: "Embers" },
  { id: "cyber-scan", label: "Scanline" },
];

export const TYPING_STYLES: StyleOption[] = [
  { id: "dots", label: "Classic Dots" },
  { id: "wave", label: "Pulse Wave" },
  { id: "bars", label: "Equalizer" },
  { id: "orbit", label: "Orbit Spark" },
];

export const VIDEO_BACKGROUNDS: { id: string; label: string; style: string }[] = [
  { id: "none", label: "None", style: "linear-gradient(135deg, #1f2024, #141416)" },
  { id: "blur", label: "Blur", style: "radial-gradient(circle at 30% 30%, #3b4252, #1a1a1e 70%)" },
  { id: "neon-studio", label: "Neon Studio", style: "linear-gradient(135deg, #312e81, #701a75 55%, #0e7490)" },
  { id: "aurora-night", label: "Aurora Night", style: "linear-gradient(160deg, #064e3b, #0f172a 55%, #3730a3)" },
  { id: "cozy-desk", label: "Cozy Warm", style: "linear-gradient(135deg, #451a03, #7c2d12 55%, #1c1917)" },
  { id: "custom", label: "Upload Image", style: "repeating-linear-gradient(45deg, #222327, #222327 6px, #2b2d31 6px, #2b2d31 12px)" },
];

export const ENTRANCE_SOUNDS: { id: string; label: string }[] = [
  { id: "none", label: "None" },
  { id: "chime", label: "Soft Chime" },
  { id: "synth-rise", label: "Synth Rise" },
  { id: "airhorn", label: "Airhorn" },
  { id: "fanfare", label: "Fanfare" },
  { id: "lofi-bell", label: "Lo-Fi Bell" },
  { id: "custom", label: "Custom Clip" },
];

export function displayNameClass(style?: string | null): string {
  if (!style || style === "default") return "";
  return `dn-style dn-${style}`;
}

export function profileFrameClass(frame?: string | null): string {
  if (!frame || frame === "none") return "";
  return `pf-frame pf-${frame}`;
}

export function profileEffectClass(effect?: string | null): string {
  if (!effect || effect === "none") return "";
  return `pe-effect pe-${effect}`;
}
