import React, { useCallback, useEffect, useRef, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import {
  Crop,
  Pencil,
  Pipette,
  Redo2,
  RotateCcw,
  Smile,
  Type,
  Undo2,
  Upload,
  X,
} from "lucide-react";
import { apiPickFiles, apiSaveRemixImage, blobUrl } from "../lib/bridge";
import { EASE_FLUID, TRANSITION_EXIT } from "../lib/motion";
import type { CustomEmoji, CustomSticker, StagedAttachment } from "../lib/types";

interface ImageRemixModalProps {
  open: boolean;
  initialSrc: string | null;
  initialFilename: string;
  customEmojis: CustomEmoji[];
  customStickers: CustomSticker[];
  blobRevisions: Record<string, number>;
  onClose: () => void;
  onAttach: (attachment: StagedAttachment) => void;
  onToast: (msg: string) => void;
}

type RemixTool = "draw" | "crop" | "text" | "stamp";

interface OverlayItem {
  id: string;
  kind: "text" | "emoji" | "image";
  x: number;
  y: number;
  content: string;
  color: string;
  size: number;
}

const BRUSH_SWATCHES = ["#ffffff", "#000000", "#5865f2", "#eb459e", "#3ba55d", "#faa61a", "#ed4245", "#00a8fc"];
const QUICK_STAMPS = ["🔥", "😂", "⚡", "👑", "🚀", "💀", "❤️", "✨", "🎉", "🦀"];

export const ImageRemixModal: React.FC<ImageRemixModalProps> = ({
  open,
  initialSrc,
  initialFilename,
  customEmojis,
  customStickers,
  blobRevisions,
  onClose,
  onAttach,
  onToast,
}) => {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const stageRef = useRef<HTMLDivElement | null>(null);

  const [tool, setTool] = useState<RemixTool>("draw");
  const [brushColor, setBrushColor] = useState("#eb459e");
  const [brushSize, setBrushSize] = useState(6);
  const [textDraft, setTextDraft] = useState("ChudCord");
  const [textSize, setTextSize] = useState(32);
  const [filename, setFilename] = useState(initialFilename || "remix.png");

  const [overlays, setOverlays] = useState<OverlayItem[]>([]);
  const [draggingId, setDraggingId] = useState<string | null>(null);
  const dragOffsetRef = useRef<{ dx: number; dy: number }>({ dx: 0, dy: 0 });

  const [cropRect, setCropRect] = useState<{ x: number; y: number; w: number; h: number } | null>(null);
  const cropStartRef = useRef<{ x: number; y: number } | null>(null);

  const isDrawingRef = useRef(false);
  const [history, setHistory] = useState<string[]>([]);
  const [historyIdx, setHistoryIdx] = useState(-1);
  const [saving, setSaving] = useState(false);

  const pushHistory = useCallback(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const snap = canvas.toDataURL("image/png");
    setHistory((prev) => {
      const sliced = prev.slice(0, historyIdx + 1);
      const next = [...sliced, snap].slice(-20);
      setHistoryIdx(next.length - 1);
      return next;
    });
  }, [historyIdx]);

  const drawBlankCanvas = useCallback((w = 720, h = 420) => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    canvas.width = w;
    canvas.height = h;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    const grad = ctx.createLinearGradient(0, 0, w, h);
    grad.addColorStop(0, "#1e1f2e");
    grad.addColorStop(1, "#2b2d42");
    ctx.fillStyle = grad;
    ctx.fillRect(0, 0, w, h);
    const snap = canvas.toDataURL("image/png");
    setHistory([snap]);
    setHistoryIdx(0);
  }, []);

  const loadImageOntoCanvas = useCallback((src: string) => {
    const img = new Image();
    img.crossOrigin = "anonymous";
    img.onload = () => {
      const canvas = canvasRef.current;
      if (!canvas) return;
      const maxW = 860;
      const maxH = 520;
      let w = img.naturalWidth || 640;
      let h = img.naturalHeight || 360;
      const scale = Math.min(1, maxW / w, maxH / h);
      w = Math.max(120, Math.round(w * scale));
      h = Math.max(120, Math.round(h * scale));
      canvas.width = w;
      canvas.height = h;
      const ctx = canvas.getContext("2d");
      if (!ctx) return;
      ctx.clearRect(0, 0, w, h);
      ctx.drawImage(img, 0, 0, w, h);
      const snap = canvas.toDataURL("image/png");
      setHistory([snap]);
      setHistoryIdx(0);
      setOverlays([]);
      setCropRect(null);
    };
    img.onerror = () => {
      drawBlankCanvas();
      onToast("Could not decode image — opened blank canvas");
    };
    img.src = src;
  }, [drawBlankCanvas, onToast]);

  useEffect(() => {
    if (!open) return;
    setTool("draw");
    setOverlays([]);
    setCropRect(null);
    const baseName = (initialFilename || "remix.png").replace(/\.[^.]+$/, "");
    setFilename(`${baseName}-remix.png`);
    requestAnimationFrame(() => {
      if (initialSrc) {
        loadImageOntoCanvas(initialSrc);
      } else {
        drawBlankCanvas();
      }
    });
  }, [open, initialSrc, initialFilename, loadImageOntoCanvas, drawBlankCanvas]);

  const restoreHistory = (idx: number) => {
    if (idx < 0 || idx >= history.length) return;
    const canvas = canvasRef.current;
    if (!canvas) return;
    const img = new Image();
    img.onload = () => {
      canvas.width = img.naturalWidth;
      canvas.height = img.naturalHeight;
      const ctx = canvas.getContext("2d");
      ctx?.clearRect(0, 0, canvas.width, canvas.height);
      ctx?.drawImage(img, 0, 0);
    };
    img.src = history[idx];
    setHistoryIdx(idx);
  };

  const getCanvasPoint = (e: React.PointerEvent<HTMLCanvasElement>) => {
    const canvas = canvasRef.current!;
    const rect = canvas.getBoundingClientRect();
    const scaleX = canvas.width / rect.width;
    const scaleY = canvas.height / rect.height;
    return {
      x: (e.clientX - rect.left) * scaleX,
      y: (e.clientY - rect.top) * scaleY,
    };
  };

  const handlePointerDown = (e: React.PointerEvent<HTMLCanvasElement>) => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const pt = getCanvasPoint(e);
    if (tool === "draw") {
      const ctx = canvas.getContext("2d");
      if (!ctx) return;
      isDrawingRef.current = true;
      ctx.strokeStyle = brushColor;
      ctx.lineWidth = brushSize;
      ctx.lineCap = "round";
      ctx.lineJoin = "round";
      ctx.beginPath();
      ctx.moveTo(pt.x, pt.y);
      ctx.lineTo(pt.x + 0.1, pt.y + 0.1);
      ctx.stroke();
      canvas.setPointerCapture(e.pointerId);
    } else if (tool === "crop") {
      cropStartRef.current = pt;
      setCropRect({ x: pt.x, y: pt.y, w: 0, h: 0 });
      canvas.setPointerCapture(e.pointerId);
    }
  };

  const handlePointerMove = (e: React.PointerEvent<HTMLCanvasElement>) => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const pt = getCanvasPoint(e);
    if (tool === "draw" && isDrawingRef.current) {
      const ctx = canvas.getContext("2d");
      if (!ctx) return;
      ctx.lineTo(pt.x, pt.y);
      ctx.stroke();
    } else if (tool === "crop" && cropStartRef.current) {
      const sx = cropStartRef.current.x;
      const sy = cropStartRef.current.y;
      setCropRect({
        x: Math.min(sx, pt.x),
        y: Math.min(sy, pt.y),
        w: Math.abs(pt.x - sx),
        h: Math.abs(pt.y - sy),
      });
    }
  };

  const handlePointerUp = () => {
    if (tool === "draw" && isDrawingRef.current) {
      isDrawingRef.current = false;
      pushHistory();
    }
    cropStartRef.current = null;
  };

  const applyCrop = () => {
    const canvas = canvasRef.current;
    if (!canvas || !cropRect || cropRect.w < 16 || cropRect.h < 16) return;
    const sx = Math.max(0, Math.round(cropRect.x));
    const sy = Math.max(0, Math.round(cropRect.y));
    const sw = Math.min(canvas.width - sx, Math.round(cropRect.w));
    const sh = Math.min(canvas.height - sy, Math.round(cropRect.h));
    if (sw < 16 || sh < 16) return;
    const tmp = document.createElement("canvas");
    tmp.width = sw;
    tmp.height = sh;
    tmp.getContext("2d")?.drawImage(canvas, sx, sy, sw, sh, 0, 0, sw, sh);
    canvas.width = sw;
    canvas.height = sh;
    canvas.getContext("2d")?.drawImage(tmp, 0, 0);
    setCropRect(null);
    setOverlays((prev) =>
      prev.map((ov) => ({
        ...ov,
        x: Math.max(8, ov.x - sx),
        y: Math.max(8, ov.y - sy),
      }))
    );
    pushHistory();
    onToast(`Cropped to ${sw}×${sh}`);
  };

  const addTextOverlay = () => {
    const txt = textDraft.trim();
    if (!txt) return;
    const canvas = canvasRef.current;
    setOverlays((prev) => [
      ...prev,
      {
        id: `ov-${Date.now()}`,
        kind: "text",
        x: (canvas?.width ?? 640) * 0.25,
        y: (canvas?.height ?? 360) * 0.25,
        content: txt,
        color: brushColor,
        size: textSize,
      },
    ]);
  };

  const addEmojiStamp = (emoji: string) => {
    const canvas = canvasRef.current;
    setOverlays((prev) => [
      ...prev,
      {
        id: `ov-${Date.now()}-${Math.random()}`,
        kind: "emoji",
        x: (canvas?.width ?? 640) * 0.42,
        y: (canvas?.height ?? 360) * 0.35,
        content: emoji,
        color: "#ffffff",
        size: 56,
      },
    ]);
  };

  const addImageStamp = (src: string) => {
    const canvas = canvasRef.current;
    setOverlays((prev) => [
      ...prev,
      {
        id: `ov-${Date.now()}-${Math.random()}`,
        kind: "image",
        x: (canvas?.width ?? 640) * 0.38,
        y: (canvas?.height ?? 360) * 0.32,
        content: src,
        color: "#ffffff",
        size: 84,
      },
    ]);
  };

  const handleLoadImage = async () => {
    const picked = await apiPickFiles(false, "image");
    if (picked.length === 0) return;
    const item = picked[0];
    const url = item.previewDataUrl ?? blobUrl(item.hash, blobRevisions[item.hash]);
    if (url) {
      setFilename(`${item.filename.replace(/\.[^.]+$/, "")}-remix.png`);
      loadImageOntoCanvas(url);
    }
  };

  const handleAttachRemix = async () => {
    const canvas = canvasRef.current;
    if (!canvas || saving) return;
    setSaving(true);
    try {
      const out = document.createElement("canvas");
      out.width = canvas.width;
      out.height = canvas.height;
      const ctx = out.getContext("2d");
      if (!ctx) return;
      ctx.drawImage(canvas, 0, 0);

      for (const ov of overlays) {
        if (ov.kind === "text") {
          ctx.font = `800 ${ov.size}px Inter, sans-serif`;
          ctx.textBaseline = "top";
          ctx.lineWidth = Math.max(2, Math.round(ov.size / 10));
          ctx.strokeStyle = "rgba(0,0,0,0.65)";
          ctx.strokeText(ov.content, ov.x, ov.y);
          ctx.fillStyle = ov.color;
          ctx.fillText(ov.content, ov.x, ov.y);
        } else if (ov.kind === "emoji") {
          ctx.font = `${ov.size}px "Segoe UI Emoji", "Apple Color Emoji", sans-serif`;
          ctx.textBaseline = "top";
          ctx.fillText(ov.content, ov.x, ov.y);
        } else if (ov.kind === "image") {
          await new Promise<void>((resolve) => {
            const img = new Image();
            img.crossOrigin = "anonymous";
            img.onload = () => {
              ctx.drawImage(img, ov.x, ov.y, ov.size, ov.size);
              resolve();
            };
            img.onerror = () => resolve();
            img.src = ov.content;
          });
        }
      }

      const dataUrl = out.toDataURL("image/png");
      const staged = await apiSaveRemixImage(dataUrl, filename);
      onAttach(staged);
      onToast("Remix attached to composer!");
      onClose();
    } catch (e) {
      onToast(e instanceof Error ? e.message : String(e));
    } finally {
      setSaving(false);
    }
  };

  const canvasRect = canvasRef.current?.getBoundingClientRect();
  const displayScaleX = canvasRef.current && canvasRect ? canvasRect.width / canvasRef.current.width : 1;
  const displayScaleY = canvasRef.current && canvasRect ? canvasRect.height / canvasRef.current.height : 1;

  return (
    <AnimatePresence>
      {open && (
        <motion.div
          key="remix-backdrop"
          className="modal-backdrop"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1, transition: { duration: 0.18 } }}
          exit={{ opacity: 0, transition: TRANSITION_EXIT }}
          onClick={onClose}
        >
          <motion.div
            className="remix-modal"
            role="dialog"
            aria-label="Image Remix Editor"
            initial={{ opacity: 0, scale: 0.95, y: 12 }}
            animate={{ opacity: 1, scale: 1, y: 0, transition: { duration: 0.22, ease: EASE_FLUID } }}
            exit={{ opacity: 0, scale: 0.96, y: 8, transition: TRANSITION_EXIT }}
            onClick={(e) => e.stopPropagation()}
          >
            <div className="p3-modal-header" style={{ padding: "14px 18px", borderBottom: "1px solid var(--border-subtle)" }}>
              <div>
                <h2 className="p3-modal-title">Image Remix</h2>
                <div className="p3-modal-sub">Crop, draw, add text, or stamp custom emojis & stickers before sending.</div>
              </div>
              <div style={{ display: "flex", gap: 6, alignItems: "center" }}>
                <button className="btn-secondary" style={{ display: "inline-flex", alignItems: "center", gap: 5, fontSize: 12 }} onClick={() => void handleLoadImage()}>
                  <Upload size={13} /> Load Image
                </button>
                <button className="titlebar-btn" onClick={onClose} aria-label="Close">
                  <X size={18} />
                </button>
              </div>
            </div>

            <div className="remix-body">
              <div className="remix-toolbar">
                {(
                  [
                    { id: "draw", label: "Draw", icon: <Pencil size={14} /> },
                    { id: "crop", label: "Crop", icon: <Crop size={14} /> },
                    { id: "text", label: "Text", icon: <Type size={14} /> },
                    { id: "stamp", label: "Stamps", icon: <Smile size={14} /> },
                  ] as const
                ).map((t) => (
                  <button
                    key={t.id}
                    className={`remix-tool-btn${tool === t.id ? " active" : ""}`}
                    onClick={() => setTool(t.id)}
                  >
                    {t.icon}
                    <span>{t.label}</span>
                  </button>
                ))}
                <div className="remix-tool-sep" />
                <button className="remix-tool-btn" disabled={historyIdx <= 0} onClick={() => restoreHistory(historyIdx - 1)} title="Undo">
                  <Undo2 size={14} />
                </button>
                <button className="remix-tool-btn" disabled={historyIdx >= history.length - 1} onClick={() => restoreHistory(historyIdx + 1)} title="Redo">
                  <Redo2 size={14} />
                </button>
                <button
                  className="remix-tool-btn"
                  title="Reset Canvas"
                  onClick={() => {
                    if (initialSrc) loadImageOntoCanvas(initialSrc);
                    else drawBlankCanvas();
                  }}
                >
                  <RotateCcw size={14} />
                </button>
              </div>

              <div className="remix-options-bar">
                {(tool === "draw" || tool === "text") && (
                  <div style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap" }}>
                    {BRUSH_SWATCHES.map((c) => (
                      <button
                        key={c}
                        type="button"
                        className={`p3-swatch${brushColor.toLowerCase() === c ? " active" : ""}`}
                        style={{ width: 20, height: 20, background: c }}
                        onClick={() => setBrushColor(c)}
                      />
                    ))}
                    <label className="color-swatch-trigger" title="Custom color">
                      <span className="color-swatch-dot" style={{ background: brushColor }} />
                      <Pipette size={12} />
                      <input
                        type="color"
                        value={brushColor}
                        onChange={(e) => setBrushColor(e.target.value)}
                      />
                    </label>
                  </div>
                )}

                {tool === "draw" && (
                  <label style={{ display: "flex", alignItems: "center", gap: 8, fontSize: 12, color: "var(--text-secondary)" }}>
                    Size {brushSize}px
                    <input type="range" min={2} max={28} value={brushSize} onChange={(e) => setBrushSize(Number(e.target.value))} />
                  </label>
                )}

                {tool === "crop" && (
                  <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
                    <span style={{ fontSize: 12, color: "var(--text-muted)" }}>
                      {cropRect && cropRect.w > 10
                        ? `Selection: ${Math.round(cropRect.w)}×${Math.round(cropRect.h)}px`
                        : "Drag across the image to select a crop area"}
                    </span>
                    <button className="btn-brand" style={{ padding: "5px 12px", fontSize: 12 }} disabled={!cropRect || cropRect.w < 16} onClick={applyCrop}>
                      Apply Crop
                    </button>
                  </div>
                )}

                {tool === "text" && (
                  <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
                    <input
                      className="field-input"
                      style={{ width: 180, padding: "5px 9px", fontSize: 12.5 }}
                      placeholder="Overlay text…"
                      value={textDraft}
                      onChange={(e) => setTextDraft(e.target.value)}
                    />
                    <input
                      type="range"
                      min={16}
                      max={72}
                      value={textSize}
                      onChange={(e) => setTextSize(Number(e.target.value))}
                    />
                    <button className="btn-brand" style={{ padding: "5px 12px", fontSize: 12 }} onClick={addTextOverlay}>
                      Add Text
                    </button>
                  </div>
                )}

                {tool === "stamp" && (
                  <div style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap" }}>
                    {QUICK_STAMPS.map((em) => (
                      <button key={em} className="remix-stamp-btn" onClick={() => addEmojiStamp(em)}>
                        {em}
                      </button>
                    ))}
                    {customEmojis.slice(0, 6).map((ce) => {
                      const src = blobUrl(ce.blob_hash, blobRevisions[ce.blob_hash]);
                      return src ? (
                        <button key={ce.id} className="remix-stamp-btn" title={`:${ce.name}:`} onClick={() => addImageStamp(src)}>
                          <img src={src} alt={ce.name} style={{ width: 22, height: 22, objectFit: "contain" }} />
                        </button>
                      ) : null;
                    })}
                    {customStickers.slice(0, 4).map((cs) => {
                      const src = blobUrl(cs.blob_hash, blobRevisions[cs.blob_hash]);
                      return src ? (
                        <button key={cs.id} className="remix-stamp-btn" title={cs.name} onClick={() => addImageStamp(src)}>
                          <img src={src} alt={cs.name} style={{ width: 24, height: 24, objectFit: "contain" }} />
                        </button>
                      ) : null;
                    })}
                  </div>
                )}
              </div>

              <div
                ref={stageRef}
                className="remix-canvas-stage"
                onPointerMove={(e) => {
                  if (!draggingId || !canvasRef.current) return;
                  const rect = canvasRef.current.getBoundingClientRect();
                  const nx = (e.clientX - rect.left) / (rect.width / canvasRef.current.width) - dragOffsetRef.current.dx;
                  const ny = (e.clientY - rect.top) / (rect.height / canvasRef.current.height) - dragOffsetRef.current.dy;
                  setOverlays((prev) => prev.map((o) => (o.id === draggingId ? { ...o, x: nx, y: ny } : o)));
                }}
                onPointerUp={() => setDraggingId(null)}
              >
                <div className="remix-canvas-wrap">
                  <canvas
                    ref={canvasRef}
                    className={`remix-canvas tool-${tool}`}
                    onPointerDown={handlePointerDown}
                    onPointerMove={handlePointerMove}
                    onPointerUp={handlePointerUp}
                  />
                  {cropRect && cropRect.w > 2 && cropRect.h > 2 && (
                    <div
                      className="remix-crop-box"
                      style={{
                        left: cropRect.x * displayScaleX,
                        top: cropRect.y * displayScaleY,
                        width: cropRect.w * displayScaleX,
                        height: cropRect.h * displayScaleY,
                      }}
                    />
                  )}
                  {overlays.map((ov) => (
                    <div
                      key={ov.id}
                      className="remix-overlay-item"
                      style={{
                        left: ov.x * displayScaleX,
                        top: ov.y * displayScaleY,
                        color: ov.color,
                        fontSize: ov.kind === "text" ? ov.size * displayScaleY : ov.size * displayScaleY,
                      }}
                      onPointerDown={(e) => {
                        e.stopPropagation();
                        if (!canvasRef.current) return;
                        const rect = canvasRef.current.getBoundingClientRect();
                        const px = (e.clientX - rect.left) / (rect.width / canvasRef.current.width);
                        const py = (e.clientY - rect.top) / (rect.height / canvasRef.current.height);
                        dragOffsetRef.current = { dx: px - ov.x, dy: py - ov.y };
                        setDraggingId(ov.id);
                      }}
                    >
                      {ov.kind === "image" ? (
                        <img
                          src={ov.content}
                          alt="stamp"
                          draggable={false}
                          style={{ width: ov.size * displayScaleX, height: ov.size * displayScaleY, objectFit: "contain", pointerEvents: "none" }}
                        />
                      ) : (
                        ov.content
                      )}
                      <button
                        className="remix-overlay-del"
                        title="Remove"
                        onPointerDown={(e) => e.stopPropagation()}
                        onClick={() => setOverlays((prev) => prev.filter((item) => item.id !== ov.id))}
                      >
                        ×
                      </button>
                    </div>
                  ))}
                </div>
              </div>
            </div>

            <div className="p3-modal-footer" style={{ padding: "12px 18px", borderTop: "1px solid var(--border-subtle)" }}>
              <span style={{ fontSize: 12, color: "var(--text-muted)", marginRight: "auto" }}>
                Drag text or stamps to reposition · Saved to local BLAKE3 BlobStore
              </span>
              <button className="btn-secondary" onClick={onClose}>
                Cancel
              </button>
              <button className="btn-brand" disabled={saving} onClick={() => void handleAttachRemix()}>
                {saving ? "Flattening…" : "Send / Attach Remix"}
              </button>
            </div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
};
