import React, { useEffect, useRef } from "react";
import { apiSubscribeVideoStream, isTauri } from "../lib/bridge";
import type { VideoStreamStats } from "../lib/types";

interface VideoCanvasProps {
  streamKey: string;
  label?: string;
  mode?: "screen" | "webcam";
  bgMode?: string;
  className?: string;
  onStats?: (stats: VideoStreamStats) => void;
}

/**
 * High-throughput binary `"CHV1"` Tile-Delta canvas renderer.
 * Receives raw `ArrayBuffer` frames over a Tauri binary `Channel` (zero base64 JSON!)
 * and composites dirty 128×64 tiles directly with `createImageBitmap` + `drawImage`.
 * In `!isTauri()` browser preview mode, renders a live animated 4K60 / webcam preview card.
 */
export const VideoCanvas: React.FC<VideoCanvasProps> = ({
  streamKey,
  label,
  mode = "screen",
  bgMode = "none",
  className,
  onStats,
}) => {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const onStatsRef = useRef(onStats);
  onStatsRef.current = onStats;

  useEffect(() => {
    let cancelled = false;
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    if (isTauri()) {
      let frameCounter = 0;
      let windowStart = performance.now();
      let bytesAccum = 0;
      let reportedFps = 0;
      let reportedKbps = 0;

      const handleBinary = async (buf: ArrayBuffer) => {
        if (cancelled || buf.byteLength < 24) return;
        const dv = new DataView(buf);
        const magic = dv.getUint32(0, true);
        if (magic !== 0x43485631) return;

        const width = dv.getUint16(4, true);
        const height = dv.getUint16(6, true);
        const fpsX10 = dv.getUint16(8, true);
        const bitrateHdr = dv.getUint32(10, true);
        const flags = dv.getUint8(18);
        const hopCount = dv.getUint8(19);
        const tileCount = dv.getUint16(20, true);
        const isKeyframe = (flags & 1) !== 0;

        if (canvas.width !== width || canvas.height !== height) {
          canvas.width = width;
          canvas.height = height;
        }

        let offset = 24;
        const jobs: Promise<void>[] = [];
        for (let i = 0; i < tileCount; i++) {
          if (offset + 12 > buf.byteLength) break;
          const tx = dv.getUint16(offset, true);
          const ty = dv.getUint16(offset + 2, true);
          const tw = dv.getUint16(offset + 4, true);
          const th = dv.getUint16(offset + 6, true);
          const jlen = dv.getUint32(offset + 8, true);
          offset += 12;
          if (offset + jlen > buf.byteLength) break;
          const slice = buf.slice(offset, offset + jlen);
          offset += jlen;
          const blob = new Blob([slice], { type: "image/jpeg" });
          jobs.push(
            createImageBitmap(blob)
              .then((bmp) => {
                if (!cancelled) {
                  ctx.drawImage(bmp, tx, ty, tw, th);
                }
                bmp.close();
              })
              .catch(() => {})
          );
        }
        await Promise.all(jobs);

        frameCounter++;
        bytesAccum += buf.byteLength;
        const now = performance.now();
        const elapsed = now - windowStart;
        if (elapsed >= 500) {
          reportedFps = (frameCounter * 1000) / elapsed;
          reportedKbps = bitrateHdr || Math.round((bytesAccum * 8) / elapsed);
          frameCounter = 0;
          bytesAccum = 0;
          windowStart = now;
        }
        onStatsRef.current?.({
          width,
          height,
          fps: reportedFps || fpsX10 / 10,
          bitrateKbps: reportedKbps || bitrateHdr,
          hopCount,
          isKeyframe,
        });
      };

      void apiSubscribeVideoStream(streamKey, (ab) => {
        void handleBinary(ab);
      });

      return () => {
        cancelled = true;
      };
    }

    // Browser preview (!isTauri()) smooth animated canvas simulation for /browser QA.
    canvas.width = mode === "webcam" ? 640 : 1280;
    canvas.height = mode === "webcam" ? 360 : 720;
    let raf = 0;
    const started = performance.now();

    const draw = (now: number) => {
      if (cancelled) return;
      const t = (now - started) / 1000;
      const w = canvas.width;
      const h = canvas.height;

      const grad = ctx.createLinearGradient(0, 0, w, h);
      if (mode === "webcam") {
        if (bgMode === "aurora" || bgMode === "gradient-aurora") {
          grad.addColorStop(0, "#1e2968");
          grad.addColorStop(1, "#0f9488");
        } else if (bgMode === "sunset") {
          grad.addColorStop(0, "#4c1d76");
          grad.addColorStop(1, "#ea580c");
        } else if (bgMode === "cyber" || bgMode === "cyber-grid") {
          grad.addColorStop(0, "#0f1026");
          grad.addColorStop(1, "#581c87");
        } else if (bgMode === "cozy" || bgMode === "cozy-desk") {
          grad.addColorStop(0, "#2c211c");
          grad.addColorStop(1, "#543a2a");
        } else if (bgMode === "midnight" || bgMode === "midnight-blur") {
          grad.addColorStop(0, "#0c1022");
          grad.addColorStop(1, "#1e294f");
        } else if (bgMode === "blur") {
          grad.addColorStop(0, "#2b2d3c");
          grad.addColorStop(1, "#1a1d28");
        } else {
          grad.addColorStop(0, "#1f2026");
          grad.addColorStop(1, "#141519");
        }
      } else {
        grad.addColorStop(0, "#10162d");
        grad.addColorStop(0.5, "#1f254f");
        grad.addColorStop(1, "#2f1b4e");
      }
      ctx.fillStyle = grad;
      ctx.fillRect(0, 0, w, h);

      if (mode === "webcam") {
        // Stylized studio silhouette to preview background modes cleanly
        if (bgMode === "cyber" || bgMode === "cyber-grid") {
          ctx.strokeStyle = "rgba(56, 189, 248, 0.25)";
          ctx.lineWidth = 1;
          for (let x = 0; x < w; x += 32) {
            ctx.beginPath();
            ctx.moveTo(x, 0);
            ctx.lineTo(x, h);
            ctx.stroke();
          }
          for (let y = 0; y < h; y += 32) {
            ctx.beginPath();
            ctx.moveTo(0, y);
            ctx.lineTo(w, y);
            ctx.stroke();
          }
        }
        if (bgMode === "blur") {
          ctx.fillStyle = "rgba(139, 92, 246, 0.16)";
          ctx.beginPath();
          ctx.arc(w * 0.18, h * 0.25, 68, 0, Math.PI * 2);
          ctx.fill();
          ctx.fillStyle = "rgba(34, 197, 94, 0.12)";
          ctx.beginPath();
          ctx.arc(w * 0.84, h * 0.3, 56, 0, Math.PI * 2);
          ctx.fill();
        }
        const bob = Math.sin(t * 1.4) * 3;
        ctx.fillStyle = "rgba(255,255,255,0.14)";
        ctx.beginPath();
        ctx.ellipse(w / 2, h * 0.92 + bob, 118, 128, 0, Math.PI, Math.PI * 2);
        ctx.fill();
        ctx.fillStyle = "rgba(255,255,255,0.22)";
        ctx.beginPath();
        ctx.arc(w / 2, h * 0.42 + bob, 56, 0, Math.PI * 2);
        ctx.fill();
        ctx.fillStyle = "rgba(255,255,255,0.78)";
        ctx.font = "600 16px Inter, sans-serif";
        ctx.textAlign = "center";
        ctx.fillText(label || "Camera Preview", w / 2, h - 22);
      } else {
        // Animated 4K60 SIMD tile-delta benchmark visual
        ctx.strokeStyle = "rgba(255,255,255,0.06)";
        ctx.lineWidth = 1;
        for (let x = 0; x < w; x += 64) {
          ctx.beginPath();
          ctx.moveTo(x, 0);
          ctx.lineTo(x, h);
          ctx.stroke();
        }
        for (let y = 0; y < h; y += 64) {
          ctx.beginPath();
          ctx.moveTo(0, y);
          ctx.lineTo(w, y);
          ctx.stroke();
        }
        const ox = w * 0.5 + Math.cos(t * 0.9) * 260;
        const oy = h * 0.48 + Math.sin(t * 1.3) * 110;
        const rad = ctx.createRadialGradient(ox, oy, 16, ox, oy, 220);
        rad.addColorStop(0, "rgba(88, 101, 242, 0.55)");
        rad.addColorStop(1, "rgba(88, 101, 242, 0)");
        ctx.fillStyle = rad;
        ctx.fillRect(0, 0, w, h);

        // Moving mock code/benchmark card
        const bx = w * 0.14;
        const by = h * 0.16;
        ctx.fillStyle = "rgba(18, 19, 24, 0.78)";
        ctx.strokeStyle = "rgba(255,255,255,0.14)";
        ctx.lineWidth = 1.5;
        ctx.beginPath();
        ctx.roundRect(bx, by, w * 0.72, h * 0.66, 16);
        ctx.fill();
        ctx.stroke();

        ctx.fillStyle = "#5865f2";
        ctx.beginPath();
        ctx.arc(bx + 26, by + 24, 6, 0, Math.PI * 2);
        ctx.fill();
        ctx.fillStyle = "#23a55a";
        ctx.beginPath();
        ctx.arc(bx + 46, by + 24, 6, 0, Math.PI * 2);
        ctx.fill();

        ctx.fillStyle = "rgba(255,255,255,0.92)";
        ctx.font = "700 32px Inter, sans-serif";
        ctx.textAlign = "left";
        ctx.fillText(label || "4K60 DXGI Screen Share", bx + 42, by + 96);
        ctx.fillStyle = "rgba(181,186,193,0.9)";
        ctx.font = "500 18px monospace";
        ctx.fillText("Tile-Delta SIMD · 3840×2160 @ 60fps · Zero Central Server", bx + 42, by + 134);

        // Animated throughput bars
        for (let i = 0; i < 20; i++) {
          const bh = 38 + Math.sin(t * 3.1 + i * 0.45) * 32 + Math.cos(t * 1.7 + i) * 18;
          ctx.fillStyle = i % 2 === 0 ? "rgba(88,101,242,0.85)" : "rgba(35,165,90,0.8)";
          ctx.beginPath();
          ctx.roundRect(bx + 42 + i * 38, by + h * 0.56 - bh, 24, Math.max(12, bh), 5);
          ctx.fill();
        }
      }

      if (Math.floor(t * 2) !== Math.floor((t - 0.016) * 2)) {
        onStatsRef.current?.({
          width: mode === "webcam" ? 1280 : 3840,
          height: mode === "webcam" ? 720 : 2160,
          fps: mode === "webcam" ? 30 : 60,
          bitrateKbps: mode === "webcam" ? 3200 : 18400,
          hopCount: 1,
          isKeyframe: false,
        });
      }
      raf = requestAnimationFrame(draw);
    };

    raf = requestAnimationFrame(draw);
    return () => {
      cancelled = true;
      cancelAnimationFrame(raf);
    };
  }, [streamKey, label, mode, bgMode]);

  return (
    <canvas
      ref={canvasRef}
      className={className}
      style={{ width: "100%", height: "100%", objectFit: "contain", display: "block" }}
    />
  );
};
