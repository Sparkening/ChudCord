import React, { useMemo, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import { Film, Search, Smile, Sticker, Upload, Zap } from "lucide-react";
import { apiPickFiles, blobUrl } from "../lib/bridge";
import { EASE_FLUID, SPRING_GLIDE, TRANSITION_EXIT } from "../lib/motion";
import type { CustomEmoji, CustomSticker, Space, StagedAttachment } from "../lib/types";

const UNICODE_GROUPS: { label: string; emojis: string[] }[] = [
  { label: "Frequently Used", emojis: ["🔥", "😂", "👍", "❤️", "🚀", "⚡", "🎉", "😭", "💀", "✨", "✅", "👀"] },
  { label: "Faces", emojis: ["😀", "😎", "🥳", "🤔", "🤯", "🥺", "🫡", "🤝", "😤", "😴", "🤡", "🫠"] },
  { label: "Symbols", emojis: ["💜", "💯", "🛡️", "🦀", "🎮", "🎧", "🖥️", "📦", "🔑", "🔔", "⭐", "💎"] },
];

interface ExpressionPickerProps {
  open: boolean;
  mode: "composer" | "reaction";
  initialTab?: "emoji" | "stickers" | "gifs";
  spaces: Space[];
  customEmojis: CustomEmoji[];
  customStickers: CustomSticker[];
  blobRevisions: Record<string, number>;
  onClose: () => void;
  onSelectEmoji: (token: string, isSuper: boolean) => void;
  onSendSticker: (sticker: CustomSticker) => void;
  onAttachGif: (attachment: StagedAttachment) => void;
}

export const ExpressionPicker: React.FC<ExpressionPickerProps> = ({
  open,
  mode,
  initialTab = "emoji",
  spaces,
  customEmojis,
  customStickers,
  blobRevisions,
  onClose,
  onSelectEmoji,
  onSendSticker,
  onAttachGif,
}) => {
  const [tab, setTab] = useState<"emoji" | "stickers" | "gifs">(initialTab);
  const [query, setQuery] = useState("");
  const [superMode, setSuperMode] = useState(false);

  const spaceName = useMemo(
    () => new Map(spaces.map((s) => [s.id, s.name])),
    [spaces]
  );

  const q = query.trim().toLowerCase();

  const groupedEmojis = useMemo(() => {
    const map = new Map<string, CustomEmoji[]>();
    for (const ce of customEmojis) {
      if (q && !ce.name.toLowerCase().includes(q)) continue;
      const list = map.get(ce.space_id) ?? [];
      list.push(ce);
      map.set(ce.space_id, list);
    }
    return Array.from(map.entries());
  }, [customEmojis, q]);

  const groupedStickers = useMemo(() => {
    const map = new Map<string, CustomSticker[]>();
    for (const cs of customStickers) {
      if (
        q &&
        !cs.name.toLowerCase().includes(q) &&
        !cs.tags.toLowerCase().includes(q) &&
        !cs.description.toLowerCase().includes(q)
      ) {
        continue;
      }
      const list = map.get(cs.space_id) ?? [];
      list.push(cs);
      map.set(cs.space_id, list);
    }
    return Array.from(map.entries());
  }, [customStickers, q]);

  const animatedItems = useMemo(
    () => [
      ...customEmojis
        .filter((e) => e.animated && (!q || e.name.toLowerCase().includes(q)))
        .map((e) => ({ id: `ae-${e.id}`, name: e.name, hash: e.blob_hash, mime: e.mime })),
      ...customStickers
        .filter((s) => s.animated && (!q || s.name.toLowerCase().includes(q)))
        .map((s) => ({ id: `as-${s.id}`, name: s.name, hash: s.blob_hash, mime: s.mime })),
    ],
    [customEmojis, customStickers, q]
  );

  const tabs =
    mode === "reaction"
      ? ([{ id: "emoji", label: "Emoji", icon: <Smile size={14} /> }] as const)
      : ([
          { id: "emoji", label: "Emoji", icon: <Smile size={14} /> },
          { id: "stickers", label: "Stickers", icon: <Sticker size={14} /> },
          { id: "gifs", label: "GIFs", icon: <Film size={14} /> },
        ] as const);

  return (
    <AnimatePresence>
      {open && (
        <>
          <div className="expr-scrim" onClick={onClose} />
          <motion.div
            key="expr-picker"
            className="expression-picker"
            role="dialog"
            aria-label="Expression Picker"
            initial={{ opacity: 0, y: 10, scale: 0.96 }}
            animate={{ opacity: 1, y: 0, scale: 1, transition: { duration: 0.18, ease: EASE_FLUID } }}
            exit={{ opacity: 0, y: 8, scale: 0.96, transition: TRANSITION_EXIT }}
            onClick={(e) => e.stopPropagation()}
          >
            <div className="expr-tabs">
              {tabs.map((t) => (
                <button
                  key={t.id}
                  className={`expr-tab${tab === t.id ? " active" : ""}`}
                  onClick={() => setTab(t.id)}
                >
                  {tab === t.id && (
                    <motion.span layoutId="expr-tab-pill" className="expr-tab-pill" transition={SPRING_GLIDE} />
                  )}
                  <span style={{ position: "relative", zIndex: 1, display: "inline-flex", alignItems: "center", gap: 5 }}>
                    {t.icon}
                    {t.label}
                  </span>
                </button>
              ))}
              {mode === "reaction" && (
                <button
                  className={`expr-super-toggle${superMode ? " active" : ""}`}
                  title="Toggle Super Reaction"
                  onClick={() => setSuperMode((v) => !v)}
                >
                  <Zap size={13} /> Super
                </button>
              )}
            </div>

            <div className="expr-search-row">
              <Search size={13} color="var(--text-muted)" />
              <input
                placeholder={
                  tab === "stickers"
                    ? "Search global stickers…"
                    : tab === "gifs"
                    ? "Search animated GIFs…"
                    : "Find the perfect emoji…"
                }
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                autoFocus
              />
            </div>

            <div className="expr-scroll">
              {tab === "emoji" && (
                <>
                  {groupedEmojis.map(([sid, list]) => (
                    <div key={sid} className="expr-group">
                      <div className="section-kicker" style={{ marginBottom: 6 }}>
                        {spaceName.get(sid) ?? "Server"} · {list.length}
                      </div>
                      <div className="expr-emoji-grid">
                        {list.map((ce) => {
                          const src = blobUrl(ce.blob_hash, blobRevisions[ce.blob_hash]);
                          return (
                            <button
                              key={ce.id}
                              className="expr-emoji-btn"
                              title={`:${ce.name}: (${spaceName.get(sid) ?? "Server"})`}
                              onClick={() => {
                                onSelectEmoji(`:${ce.name}:`, superMode);
                                onClose();
                              }}
                            >
                              {src ? (
                                <img src={src} alt={ce.name} className="expr-emoji-img" />
                              ) : (
                                <span>:{ce.name.slice(0, 2)}:</span>
                              )}
                            </button>
                          );
                        })}
                      </div>
                    </div>
                  ))}

                  {UNICODE_GROUPS.map((grp) => (
                    <div key={grp.label} className="expr-group">
                      <div className="section-kicker" style={{ marginBottom: 6 }}>
                        {grp.label}
                      </div>
                      <div className="expr-emoji-grid">
                        {grp.emojis.map((em) => (
                          <button
                            key={em}
                            className="expr-emoji-btn"
                            onClick={() => {
                              onSelectEmoji(em, superMode);
                              onClose();
                            }}
                          >
                            {em}
                          </button>
                        ))}
                      </div>
                    </div>
                  ))}
                </>
              )}

              {tab === "stickers" && (
                <>
                  {groupedStickers.length === 0 ? (
                    <div style={{ color: "var(--text-muted)", fontSize: 12.5, padding: 14, textAlign: "center" }}>
                      No custom stickers yet. Upload PNG/GIF/WebP stickers in Server Settings → Stickers.
                    </div>
                  ) : (
                    groupedStickers.map(([sid, list]) => (
                      <div key={sid} className="expr-group">
                        <div className="section-kicker" style={{ marginBottom: 6 }}>
                          {spaceName.get(sid) ?? "Server"} · {list.length}
                        </div>
                        <div className="expr-sticker-grid">
                          {list.map((cs) => {
                            const src = blobUrl(cs.blob_hash, blobRevisions[cs.blob_hash]);
                            return (
                              <button
                                key={cs.id}
                                className="expr-sticker-btn"
                                title={cs.description || cs.name}
                                onClick={() => {
                                  onSendSticker(cs);
                                  onClose();
                                }}
                              >
                                {src && <img src={src} alt={cs.name} className="expr-sticker-img" />}
                                <span className="expr-sticker-name">{cs.name}</span>
                              </button>
                            );
                          })}
                        </div>
                      </div>
                    ))
                  )}
                </>
              )}

              {tab === "gifs" && (
                <div className="expr-group">
                  <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 8 }}>
                    <span className="section-kicker">Animated P2P Library</span>
                    <button
                      className="btn-secondary"
                      style={{ padding: "4px 9px", fontSize: 11.5, display: "inline-flex", alignItems: "center", gap: 4 }}
                      onClick={async () => {
                        const picked = await apiPickFiles(false, "image");
                        if (picked[0]) {
                          onAttachGif(picked[0]);
                          onClose();
                        }
                      }}
                    >
                      <Upload size={12} /> Upload GIF
                    </button>
                  </div>
                  <div className="expr-sticker-grid">
                    {animatedItems.map((item) => {
                      const src = blobUrl(item.hash, blobRevisions[item.hash]);
                      return (
                        <button
                          key={item.id}
                          className="expr-sticker-btn"
                          title={item.name}
                          onClick={() => {
                            onAttachGif({
                              hash: item.hash,
                              filename: `${item.name}.${item.mime === "image/webp" ? "webp" : "gif"}`,
                              mime: item.mime,
                              size_bytes: 0,
                              animated: true,
                              previewDataUrl: src ?? undefined,
                            });
                            onClose();
                          }}
                        >
                          {src && <img src={src} alt={item.name} className="expr-sticker-img" />}
                          <span className="expr-sticker-name">{item.name}</span>
                        </button>
                      );
                    })}
                  </div>
                </div>
              )}
            </div>
          </motion.div>
        </>
      )}
    </AnimatePresence>
  );
};
