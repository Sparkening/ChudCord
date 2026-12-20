import React, { useEffect } from "react";
import { AnimatePresence, motion } from "motion/react";
import { EASE_FLUID, TRANSITION_EXIT } from "../lib/motion";
import type { ContextMenuState } from "../lib/types";

interface ContextMenuProps {
  menu: ContextMenuState | null;
  onClose: () => void;
}

export const ContextMenu: React.FC<ContextMenuProps> = ({ menu, onClose }) => {
  useEffect(() => {
    if (!menu) return;
    const handler = () => onClose();
    const keyHandler = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("click", handler);
    window.addEventListener("keydown", keyHandler);
    return () => {
      window.removeEventListener("click", handler);
      window.removeEventListener("keydown", keyHandler);
    };
  }, [menu, onClose]);

  const clampedX = menu ? Math.min(menu.x, window.innerWidth - 220) : 0;
  const clampedY = menu ? Math.min(menu.y, window.innerHeight - menu.items.length * 36 - 20) : 0;

  return (
    <AnimatePresence>
      {menu && (
        <motion.div
          key={`${menu.x}-${menu.y}`}
          className="context-menu"
          style={{ left: Math.max(8, clampedX), top: Math.max(8, clampedY), transformOrigin: "top left" }}
          initial={{ opacity: 0, scale: 0.94, y: -5 }}
          animate={{ opacity: 1, scale: 1, y: 0, transition: { duration: 0.16, ease: EASE_FLUID } }}
          exit={{ opacity: 0, scale: 0.95, y: -3, transition: TRANSITION_EXIT }}
          onClick={(e) => e.stopPropagation()}
        >
          {menu.items.map((item, idx) => (
            <React.Fragment key={`${item.label}-${idx}`}>
              {item.separatorBefore && <div className="context-sep" />}
              <button
                className={`menu-item${item.danger ? " danger" : ""}`}
                onClick={() => {
                  item.onClick();
                  onClose();
                }}
              >
                {item.label}
              </button>
            </React.Fragment>
          ))}
        </motion.div>
      )}
    </AnimatePresence>
  );
};
