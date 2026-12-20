import React, { useEffect, useMemo, useRef, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import {
  Download,
  Film,
  Monitor,
  Pause,
  Play,
  Search,
  Send,
  Volume2,
  VolumeX,
  X,
} from "lucide-react";
import {
  apiListCaptureSources,
  apiSaveBlobAs,
  formatBytes,
  isTauri,
} from "../lib/bridge";
import { EASE_FLUID, TRANSITION_EXIT } from "../lib/motion";
import type {
  CaptureSourceInfo,
  Channel,
  SavedClipInfo,
  SoundboardClip,
  Space,
} from "../lib/types";

// =============================================================================
// Screen Share Picker Modal (Screens / Apps, 720p–4K60, WASAPI Loopback)
// =============================================================================
interface ScreenSharePickerModalProps {
  open: boolean;
  defaultHeight: number;
  defaultFps: number;
  defaultSystemAudio: boolean;
  onClose: () => void;
  onStartShare: (opts: {
    sourceId: string;
    width: number;
    height: number;
    fps: number;
    systemAudio: boolean;
    title: string;
  }) => Promise<void>;
}

const RES_PRESETS = [
  { id: 720, label: "720p", w: 1280, h: 720 },
  { id: 1080, label: "1080p", w: 1920, h: 1080 },
  { id: 1440, label: "1440p", w: 2560, h: 1440 },
  { id: 2160, label: "4K / Source", w: 3840, h: 2160 },
];

export const ScreenSharePickerModal: React.FC<ScreenSharePickerModalProps> = ({
  open,
  defaultHeight,
  defaultFps,
  defaultSystemAudio,
  onClose,
  onStartShare,
}) => {
  const [tab, setTab] = useState<"screens" | "apps">("screens");
  const [sources, setSources] = useState<CaptureSourceInfo[]>([]);
  const [loading, setLoading] = useState(false);
  const [selectedId, setSelectedId] = useState<string>("");
  const [resId, setResId] = useState(defaultHeight || 2160);
  const [fps, setFps] = useState(defaultFps || 60);
  const [sysAudio, setSysAudio] = useState(defaultSystemAudio);

  useEffect(() => {
    if (!open) return;
    setLoading(true);
    setResId(defaultHeight || 2160);
    setFps(defaultFps || 60);
    setSysAudio(defaultSystemAudio);
    void apiListCaptureSources()
      .then((list) => {
        setSources(list);
        if (list.length > 0) setSelectedId(list[0].id);
      })
      .finally(() => setLoading(false));
  }, [open, defaultHeight, defaultFps, defaultSystemAudio]);

  const filtered = useMemo(
    () => sources.filter((s) => (tab === "screens" ? s.is_monitor : !s.is_monitor)),
    [sources, tab]
  );

  const goLive = async () => {
    const src = sources.find((s) => s.id === selectedId) ?? filtered[0];
    if (!src) return;
    const preset = RES_PRESETS.find((r) => r.id === resId) ?? RES_PRESETS[3];
    const targetW = resId === 2160 && src.width > 0 ? Math.min(3840, src.width) : preset.w;
    const targetH = resId === 2160 && src.height > 0 ? Math.min(2160, src.height) : preset.h;
    await onStartShare({
      sourceId: src.id,
      width: targetW,
      height: targetH,
      fps,
      systemAudio: sysAudio,
      title: src.title,
    });
    onClose();
  };

  return (
    <AnimatePresence>
      {open && (
        <motion.div
          key="ss-picker-bg"
          className="modal-backdrop"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1, transition: { duration: 0.16 } }}
          exit={{ opacity: 0, transition: TRANSITION_EXIT }}
          onClick={onClose}
        >
          <motion.div
            className="small-modal ss-picker-modal"
            role="dialog"
            aria-label="Screen Share"
            initial={{ opacity: 0, scale: 0.95, y: 12 }}
            animate={{ opacity: 1, scale: 1, y: 0, transition: { duration: 0.22, ease: EASE_FLUID } }}
            exit={{ opacity: 0, scale: 0.96, y: 8, transition: TRANSITION_EXIT }}
            onClick={(e) => e.stopPropagation()}
          >
            <div className="p3-modal-header">
              <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                <Monitor size={18} color="var(--brand)" />
                <h2 className="p3-modal-title">Screen Share</h2>
              </div>
              <button className="titlebar-btn" onClick={onClose} aria-label="Close">
                <X size={18} />
              </button>
            </div>

            <div className="p3-tabs">
              <button
                className={`p3-tab${tab === "screens" ? " active" : ""}`}
                onClick={() => setTab("screens")}
              >
                Screens
              </button>
              <button
                className={`p3-tab${tab === "apps" ? " active" : ""}`}
                onClick={() => setTab("apps")}
              >
                Applications
              </button>
            </div>

            <div className="ss-source-grid">
              {loading && (
                <div style={{ gridColumn: "1 / -1", color: "var(--text-muted)", fontSize: 13, padding: 18, textAlign: "center" }}>
                  Scanning displays & windows…
                </div>
              )}
              {!loading && filtered.length === 0 && (
                <div style={{ gridColumn: "1 / -1", color: "var(--text-muted)", fontSize: 13, padding: 18, textAlign: "center" }}>
                  No {tab === "screens" ? "monitors" : "open applications"} detected.
                </div>
              )}
              {!loading &&
                filtered.map((s) => (
                  <button
                    key={s.id}
                    type="button"
                    className={`ss-source-tile${selectedId === s.id ? " active" : ""}`}
                    onClick={() => setSelectedId(s.id)}
                  >
                    <img src={s.thumb_url} alt={s.title} className="ss-source-thumb" />
                    <div className="ss-source-meta">
                      <span className="ss-source-title">{s.title}</span>
                      <span className="ss-source-sub">{s.app_name || `${s.width}×${s.height}`}</span>
                    </div>
                  </button>
                ))}
            </div>

            <div className="ss-quality-panel">
              <div className="ss-quality-row">
                <span className="section-kicker">Resolution</span>
                <div className="ss-pill-group">
                  {RES_PRESETS.map((r) => (
                    <button
                      key={r.id}
                      type="button"
                      className={`ss-pill${resId === r.id ? " active" : ""}`}
                      onClick={() => setResId(r.id)}
                    >
                      {r.label}
                    </button>
                  ))}
                </div>
              </div>
              <div className="ss-quality-row">
                <span className="section-kicker">Frame Rate</span>
                <div className="ss-pill-group">
                  {[30, 60].map((f) => (
                    <button
                      key={f}
                      type="button"
                      className={`ss-pill${fps === f ? " active" : ""}`}
                      onClick={() => setFps(f)}
                    >
                      {f} FPS
                    </button>
                  ))}
                </div>
              </div>
              <label className="ss-audio-toggle">
                <div>
                  <div style={{ fontWeight: 600, fontSize: 13 }}>System Audio (WASAPI Loopback)</div>
                  <div style={{ fontSize: 11.5, color: "var(--text-muted)" }}>
                    Streams stereo Opus 192 kbps audio with your capture
                  </div>
                </div>
                <button
                  type="button"
                  className={`toggle-switch${sysAudio ? " on" : ""}`}
                  onClick={() => setSysAudio((v) => !v)}
                />
              </label>
            </div>

            <div className="p3-modal-footer">
              <button className="btn-secondary" onClick={onClose}>
                Cancel
              </button>
              <button className="btn-brand" onClick={() => void goLive()}>
                Go Live
              </button>
            </div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
};

// =============================================================================
// Global P2P Soundboard Popover (usable across any voice channel)
// =============================================================================
interface SoundboardPopoverProps {
  open: boolean;
  clips: SoundboardClip[];
  spaces: Space[];
  inVoice: boolean;
  onClose: () => void;
  onPlayClip: (clipIdOrPreset: string) => void;
}

export const SoundboardPopover: React.FC<SoundboardPopoverProps> = ({
  open,
  clips,
  spaces,
  inVoice,
  onClose,
  onPlayClip,
}) => {
  const [query, setQuery] = useState("");
  const [spaceFilter, setSpaceFilter] = useState<string>("all");

  const guilds = useMemo(() => spaces.filter((s) => !s.is_dm), [spaces]);
  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return clips.filter((c) => {
      if (spaceFilter !== "all" && c.space_id !== spaceFilter) return false;
      if (q && !c.name.toLowerCase().includes(q) && !c.emoji.includes(q)) return false;
      return true;
    });
  }, [clips, query, spaceFilter]);

  return (
    <AnimatePresence>
      {open && (
        <motion.div
          key="sb-popover"
          className="soundboard-popover"
          role="dialog"
          aria-label="Soundboard"
          initial={{ opacity: 0, y: 12, scale: 0.96 }}
          animate={{ opacity: 1, y: 0, scale: 1, transition: { duration: 0.18, ease: EASE_FLUID } }}
          exit={{ opacity: 0, y: 8, scale: 0.96, transition: TRANSITION_EXIT }}
          onClick={(e) => e.stopPropagation()}
        >
          <div className="sb-pop-header">
            <div style={{ display: "flex", alignItems: "center", gap: 6, fontWeight: 700 }}>
              <Volume2 size={16} color="var(--brand)" />
              <span>Soundboard</span>
            </div>
            <button className="titlebar-btn" onClick={onClose} aria-label="Close">
              <X size={16} />
            </button>
          </div>
          <div className="sb-search-wrap">
            <Search size={13} color="var(--text-muted)" />
            <input
              placeholder="Search sounds across all servers…"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
            />
          </div>
          <div className="sb-filter-row">
            <button
              className={`sb-filter-pill${spaceFilter === "all" ? " active" : ""}`}
              onClick={() => setSpaceFilter("all")}
            >
              All ({clips.length})
            </button>
            {guilds.map((g) => (
              <button
                key={g.id}
                className={`sb-filter-pill${spaceFilter === g.id ? " active" : ""}`}
                onClick={() => setSpaceFilter(g.id)}
              >
                {g.name}
              </button>
            ))}
          </div>
          <div className="sb-grid">
            {filtered.map((c) => {
              const sp = spaces.find((s) => s.id === c.space_id);
              return (
                <button
                  key={c.id}
                  className="sb-tile"
                  onClick={() => onPlayClip(c.id)}
                  title={`${c.name} (${sp?.name ?? "Guild"})`}
                >
                  <span className="sb-tile-emoji">{c.emoji}</span>
                  <span className="sb-tile-name">{c.name}</span>
                  <span className="sb-tile-sub">
                    {(c.duration_ms / 1000).toFixed(1)}s · {c.volume_pct}%
                  </span>
                </button>
              );
            })}
            {filtered.length === 0 && (
              <div style={{ gridColumn: "1 / -1", textAlign: "center", padding: 20, color: "var(--text-muted)", fontSize: 12.5 }}>
                No soundboard clips match. Upload clips in Server Settings → Soundboard.
              </div>
            )}
          </div>
          {!inVoice && (
            <div className="sb-hint">
              Previewing locally — join a voice channel to broadcast to peers.
            </div>
          )}
        </motion.div>
      )}
    </AnimatePresence>
  );
};

// =============================================================================
// Inline / Modal Clip Player (real RIFF AVI MJPEG + 48kHz stereo PCM in Tauri;
// stylized canvas preview strictly when !isTauri())
// =============================================================================
interface ParsedAvi {
  frames: Uint8Array[];
  fps: number;
  width: number;
  height: number;
  pcmStereo: Int16Array | null;
  durationMs: number;
}

function readFourCc(dv: DataView, offset: number): string {
  return String.fromCharCode(
    dv.getUint8(offset),
    dv.getUint8(offset + 1),
    dv.getUint8(offset + 2),
    dv.getUint8(offset + 3)
  );
}

function parseRiffAvi(buf: ArrayBuffer): ParsedAvi | null {
  if (buf.byteLength < 12) return null;
  const dv = new DataView(buf);
  if (readFourCc(dv, 0) !== "RIFF" || readFourCc(dv, 8) !== "AVI ") return null;

  let fps = 15;
  let width = 0;
  let height = 0;
  const frames: Uint8Array[] = [];
  const pcmChunks: Uint8Array[] = [];

  const scanList = (start: number, end: number) => {
    let pos = start;
    while (pos + 8 <= end) {
      const id = readFourCc(dv, pos);
      const size = dv.getUint32(pos + 4, true);
      const dataStart = pos + 8;
      const dataEnd = Math.min(end, dataStart + size);
      if (id === "LIST" && dataStart + 4 <= end) {
        scanList(dataStart + 4, dataEnd);
      } else if (id === "avih" && size >= 40) {
        const usec = dv.getUint32(dataStart, true);
        if (usec > 0) fps = Math.max(1, Math.min(60, Math.round(1_000_000 / usec)));
        width = dv.getUint32(dataStart + 32, true);
        height = dv.getUint32(dataStart + 36, true);
      } else if (id === "00dc" && size > 0) {
        frames.push(new Uint8Array(buf, dataStart, dataEnd - dataStart));
      } else if (id === "01wb" && size > 0) {
        pcmChunks.push(new Uint8Array(buf, dataStart, dataEnd - dataStart));
      }
      pos = dataStart + size + (size & 1);
    }
  };

  scanList(12, buf.byteLength);
  if (frames.length === 0 && pcmChunks.length === 0) return null;

  let pcmStereo: Int16Array | null = null;
  if (pcmChunks.length > 0) {
    const totalBytes = pcmChunks.reduce((acc, c) => acc + c.byteLength, 0);
    const merged = new Uint8Array(totalBytes);
    let off = 0;
    for (const c of pcmChunks) {
      merged.set(c, off);
      off += c.byteLength;
    }
    const sampleCount = Math.floor(merged.byteLength / 2);
    pcmStereo = new Int16Array(merged.buffer, merged.byteOffset, sampleCount);
  }

  const videoDur = frames.length > 0 ? Math.round((frames.length / fps) * 1000) : 0;
  const audioDur = pcmStereo ? Math.round((pcmStereo.length / 2 / 48000) * 1000) : 0;
  return {
    frames,
    fps,
    width: width || 640,
    height: height || 360,
    pcmStereo,
    durationMs: Math.max(videoDur, audioDur, 500),
  };
}

interface ClipPlayerProps {
  src: string | null;
  filename: string;
  hash: string;
  durationMs?: number;
  compact?: boolean;
}

export const ClipPlayer: React.FC<ClipPlayerProps> = ({
  src,
  filename,
  hash,
  durationMs = 8000,
  compact = false,
}) => {
  const [playing, setPlaying] = useState(false);
  const [muted, setMuted] = useState(false);
  const [progress, setProgress] = useState(0);
  const [parsed, setParsed] = useState<ParsedAvi | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);

  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const audioCtxRef = useRef<AudioContext | null>(null);
  const audioBufRef = useRef<AudioBuffer | null>(null);
  const audioSrcRef = useRef<AudioBufferSourceNode | null>(null);
  const gainRef = useRef<GainNode | null>(null);
  const progressRef = useRef(0);
  progressRef.current = progress;

  const effectiveDuration = parsed?.durationMs ?? durationMs;

  const stopAudio = () => {
    try {
      audioSrcRef.current?.stop();
    } catch {
      // ignore if already stopped
    }
    audioSrcRef.current?.disconnect();
    audioSrcRef.current = null;
  };

  // Load real RIFF AVI bytes in Tauri mode
  useEffect(() => {
    setParsed(null);
    setLoadError(null);
    stopAudio();
    audioBufRef.current = null;
    if (!isTauri() || !src) return;
    let cancelled = false;

    void fetch(src)
      .then((res) => {
        if (!res.ok) throw new Error(`HTTP ${res.status}`);
        return res.arrayBuffer();
      })
      .then((buf) => {
        if (cancelled) return;
        const avi = parseRiffAvi(buf);
        if (!avi) {
          setLoadError("Invalid or unsupported AVI clip container");
          return;
        }
        setParsed(avi);
        if (avi.pcmStereo && avi.pcmStereo.length >= 2) {
          const AudioCtx =
            window.AudioContext ||
            (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
          if (AudioCtx) {
            const ctx = audioCtxRef.current ?? new AudioCtx({ sampleRate: 48000 });
            audioCtxRef.current = ctx;
            const frameCount = Math.floor(avi.pcmStereo.length / 2);
            const abuf = ctx.createBuffer(2, frameCount, 48000);
            const left = abuf.getChannelData(0);
            const right = abuf.getChannelData(1);
            for (let i = 0; i < frameCount; i++) {
              left[i] = avi.pcmStereo[i * 2] / 32768;
              right[i] = avi.pcmStereo[i * 2 + 1] / 32768;
            }
            audioBufRef.current = abuf;
          }
        }
      })
      .catch((e) => {
        if (!cancelled) setLoadError(String(e));
      });

    return () => {
      cancelled = true;
      stopAudio();
    };
  }, [src]);

  // Keep mute synced cleanly
  useEffect(() => {
    if (gainRef.current) {
      gainRef.current.gain.value = muted ? 0 : 1;
    }
  }, [muted]);

  // Cleanup AudioContext on unmount
  useEffect(() => {
    return () => {
      stopAudio();
      void audioCtxRef.current?.close();
      audioCtxRef.current = null;
    };
  }, []);

  // Draw frame + drive synchronized audio playback
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    let cancelled = false;
    let raf = 0;

    if (isTauri()) {
      canvas.width = parsed?.width || 640;
      canvas.height = parsed?.height || 360;

      const drawRealFrame = async (idx: number) => {
        if (!parsed || parsed.frames.length === 0) return;
        const clamped = Math.max(0, Math.min(parsed.frames.length - 1, idx));
        const jpg = parsed.frames[clamped];
        const copy = new Uint8Array(jpg.byteLength);
        copy.set(jpg);
        const blob = new Blob([copy], { type: "image/jpeg" });
        try {
          const bmp = await createImageBitmap(blob);
          if (!cancelled) {
            if (canvas.width !== bmp.width || canvas.height !== bmp.height) {
              canvas.width = bmp.width;
              canvas.height = bmp.height;
            }
            ctx.drawImage(bmp, 0, 0);
          }
          bmp.close();
        } catch {
          // ignore malformed frame
        }
      };

      if (!parsed) {
        ctx.fillStyle = "#111218";
        ctx.fillRect(0, 0, canvas.width, canvas.height);
        ctx.fillStyle = "rgba(255,255,255,0.75)";
        ctx.font = "600 16px Inter, sans-serif";
        ctx.textAlign = "center";
        ctx.fillText(loadError || `Loading ${filename}…`, canvas.width / 2, canvas.height / 2);
        return;
      }

      if (!playing) {
        stopAudio();
        const frameIdx = Math.floor(progressRef.current * parsed.frames.length);
        void drawRealFrame(frameIdx);
        return;
      }

      const startOffsetSec = (progressRef.current * effectiveDuration) / 1000;
      const wallStart = performance.now();
      let lastIdx = -1;

      if (audioBufRef.current && audioCtxRef.current) {
        const ac = audioCtxRef.current;
        void ac.resume();
        const node = ac.createBufferSource();
        node.buffer = audioBufRef.current;
        const gain = ac.createGain();
        gain.gain.value = muted ? 0 : 1;
        node.connect(gain);
        gain.connect(ac.destination);
        gainRef.current = gain;
        audioSrcRef.current = node;
        if (startOffsetSec < audioBufRef.current.duration) {
          node.start(0, startOffsetSec);
        }
      }

      const tick = (now: number) => {
        if (cancelled) return;
        const elapsedMs = startOffsetSec * 1000 + (now - wallStart);
        if (elapsedMs >= effectiveDuration) {
          setProgress(1);
          setPlaying(false);
          stopAudio();
          return;
        }
        const p = elapsedMs / Math.max(effectiveDuration, 1);
        setProgress(p);
        const frameIdx = Math.floor((elapsedMs / 1000) * parsed.fps);
        if (frameIdx !== lastIdx) {
          lastIdx = frameIdx;
          void drawRealFrame(frameIdx);
        }
        raf = requestAnimationFrame(tick);
      };
      raf = requestAnimationFrame(tick);
      return () => {
        cancelled = true;
        cancelAnimationFrame(raf);
        stopAudio();
      };
    }

    // Browser preview (!isTauri()) stylized animated waveform preview
    canvas.width = 640;
    canvas.height = 360;
    const start = performance.now();
    const renderPreview = (now: number) => {
      if (cancelled) return;
      const elapsed = playing ? (now - start) % effectiveDuration : progressRef.current * effectiveDuration;
      if (playing) {
        setProgress(elapsed / Math.max(effectiveDuration, 1000));
      }
      const t = elapsed / 1000;
      const grad = ctx.createLinearGradient(0, 0, 640, 360);
      grad.addColorStop(0, "#14182a");
      grad.addColorStop(1, "#2a1b42");
      ctx.fillStyle = grad;
      ctx.fillRect(0, 0, 640, 360);

      for (let i = 0; i < 16; i++) {
        const bh = 28 + Math.abs(Math.sin(t * 4 + i * 0.6)) * 68;
        ctx.fillStyle = i % 2 === 0 ? "rgba(88, 101, 242, 0.72)" : "rgba(235, 69, 158, 0.6)";
        ctx.beginPath();
        ctx.roundRect(80 + i * 30, 250 - bh, 18, bh, 4);
        ctx.fill();
      }
      ctx.fillStyle = "rgba(255,255,255,0.92)";
      ctx.font = "700 22px Inter, sans-serif";
      ctx.textAlign = "center";
      ctx.fillText(filename, 320, 102);
      ctx.fillStyle = "rgba(181,186,193,0.85)";
      ctx.font = "500 13px monospace";
      ctx.fillText(`Clip Preview · ${(elapsed / 1000).toFixed(1)}s`, 320, 130);
      if (playing) raf = requestAnimationFrame(renderPreview);
    };
    raf = requestAnimationFrame(renderPreview);
    return () => {
      cancelled = true;
      cancelAnimationFrame(raf);
    };
  }, [playing, parsed, loadError, effectiveDuration, filename]);

  return (
    <div className={`clip-player${compact ? " compact" : ""}`}>
      <canvas ref={canvasRef} className="clip-player-canvas" />
      <div className="clip-player-bar">
        <button
          className="titlebar-btn"
          onClick={() => {
            if (!playing && progress >= 0.99) setProgress(0);
            setPlaying((v) => !v);
          }}
          title={playing ? "Pause" : "Play"}
        >
          {playing ? <Pause size={14} /> : <Play size={14} />}
        </button>
        <input
          type="range"
          min={0}
          max={100}
          value={Math.round(progress * 100)}
          onChange={(e) => {
            const next = Number(e.target.value) / 100;
            setProgress(next);
            if (playing) setPlaying(false);
          }}
          className="clip-scrub"
        />
        <span className="clip-time">{((progress * effectiveDuration) / 1000).toFixed(1)}s</span>
        <button className="titlebar-btn" onClick={() => setMuted((v) => !v)} title={muted ? "Unmute" : "Mute"}>
          {muted ? <VolumeX size={14} /> : <Volume2 size={14} />}
        </button>
        <button
          className="titlebar-btn"
          title="Save Clip As…"
          onClick={() => void apiSaveBlobAs(hash, filename)}
        >
          <Download size={14} />
        </button>
      </div>
    </div>
  );
};

// =============================================================================
// Clip Saved Modal (Preview, Trim & Share to Any Channel or DM)
// =============================================================================
interface ClipSavedModalProps {
  clip: SavedClipInfo | null;
  spaces: Space[];
  channelsBySpace: Record<string, Channel[]>;
  activeSpaceId: string | null;
  activeChannelId: string | null;
  onClose: () => void;
  onShareToChannel: (spaceId: string, channelId: string, clip: SavedClipInfo) => Promise<void>;
  onSaveTrimmed: (startMs: number, endMs: number) => Promise<void>;
}

export const ClipSavedModal: React.FC<ClipSavedModalProps> = ({
  clip,
  spaces,
  channelsBySpace,
  activeSpaceId,
  activeChannelId,
  onClose,
  onShareToChannel,
  onSaveTrimmed,
}) => {
  const [targetSpace, setTargetSpace] = useState(activeSpaceId ?? "");
  const [targetChannel, setTargetChannel] = useState(activeChannelId ?? "");
  const [trimStart, setTrimStart] = useState(0);
  const [trimEnd, setTrimEnd] = useState(100);

  useEffect(() => {
    if (!clip) return;
    const spId = activeSpaceId ?? spaces[0]?.id ?? "";
    setTargetSpace(spId);
    const chs = (channelsBySpace[spId] ?? []).filter((c) => c.kind === "Text");
    setTargetChannel(
      activeChannelId && chs.some((c) => c.id === activeChannelId)
        ? activeChannelId
        : chs[0]?.id ?? ""
    );
    setTrimStart(0);
    setTrimEnd(100);
  }, [clip, activeSpaceId, activeChannelId, spaces, channelsBySpace]);

  const targetChannels = useMemo(
    () => (channelsBySpace[targetSpace] ?? []).filter((c) => c.kind === "Text"),
    [channelsBySpace, targetSpace]
  );

  return (
    <AnimatePresence>
      {clip && (
        <motion.div
          key="clip-modal-bg"
          className="modal-backdrop"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1, transition: { duration: 0.16 } }}
          exit={{ opacity: 0, transition: TRANSITION_EXIT }}
          onClick={onClose}
        >
          <motion.div
            className="small-modal clip-modal"
            role="dialog"
            aria-label="Clip Saved"
            initial={{ opacity: 0, scale: 0.95, y: 12 }}
            animate={{ opacity: 1, scale: 1, y: 0, transition: { duration: 0.22, ease: EASE_FLUID } }}
            exit={{ opacity: 0, scale: 0.96, y: 8, transition: TRANSITION_EXIT }}
            onClick={(e) => e.stopPropagation()}
          >
            <div className="p3-modal-header">
              <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                <Film size={18} color="var(--brand)" />
                <h2 className="p3-modal-title">Clip Saved</h2>
              </div>
              <button className="titlebar-btn" onClick={onClose} aria-label="Close">
                <X size={18} />
              </button>
            </div>

            <ClipPlayer
              src={`chudblob://localhost/${clip.hash}`}
              filename={clip.filename}
              hash={clip.hash}
              durationMs={clip.duration_ms}
            />

            <div className="clip-meta-strip">
              <span>{clip.width > 0 ? `${clip.width}×${clip.height}` : "Audio Only"}</span>
              <span>{(clip.duration_ms / 1000).toFixed(1)}s</span>
              <span>{formatBytes(clip.size_bytes)}</span>
              <span>{clip.has_audio ? "Stereo 48kHz" : "No Audio"}</span>
            </div>

            <div className="clip-trim-row">
              <span className="section-kicker">Trim</span>
              <input
                type="range"
                min={0}
                max={Math.max(1, trimEnd - 5)}
                value={trimStart}
                onChange={(e) => setTrimStart(Number(e.target.value))}
              />
              <input
                type="range"
                min={Math.min(99, trimStart + 5)}
                max={100}
                value={trimEnd}
                onChange={(e) => setTrimEnd(Number(e.target.value))}
              />
              <button
                className="btn-secondary"
                style={{ fontSize: 12, padding: "5px 10px" }}
                onClick={() =>
                  void onSaveTrimmed(
                    Math.round((trimStart / 100) * clip.duration_ms),
                    Math.round((trimEnd / 100) * clip.duration_ms)
                  )
                }
              >
                Apply Trim
              </button>
            </div>

            <div className="clip-share-row">
              <select
                className="field-input"
                value={targetSpace}
                onChange={(e) => {
                  const id = e.target.value;
                  setTargetSpace(id);
                  const chs = (channelsBySpace[id] ?? []).filter((c) => c.kind === "Text");
                  setTargetChannel(chs[0]?.id ?? "");
                }}
              >
                {spaces.map((s) => (
                  <option key={s.id} value={s.id}>
                    {s.is_dm ? `@${s.name}` : s.name}
                  </option>
                ))}
              </select>
              <select
                className="field-input"
                value={targetChannel}
                onChange={(e) => setTargetChannel(e.target.value)}
              >
                {targetChannels.map((c) => (
                  <option key={c.id} value={c.id}>
                    #{c.name}
                  </option>
                ))}
              </select>
            </div>

            <div className="p3-modal-footer">
              <button
                className="btn-secondary"
                onClick={() => void apiSaveBlobAs(clip.hash, clip.filename)}
              >
                <Download size={14} /> Save File
              </button>
              <button
                className="btn-brand"
                disabled={!targetSpace || !targetChannel}
                onClick={async () => {
                  await onShareToChannel(targetSpace, targetChannel, clip);
                  onClose();
                }}
              >
                <Send size={14} /> Send to Chat
              </button>
            </div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
};
