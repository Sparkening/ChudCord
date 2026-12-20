import React from "react";
import {
  ArrowLeft,
  ArrowRight,
  Compass,
  HelpCircle,
  Inbox,
  Minus,
  Square,
  Users,
  X,
} from "lucide-react";

interface TitleBarProps {
  title: string;
  isHome: boolean;
  onBack?: () => void;
  onForward?: () => void;
  onOpenSettings: () => void;
  onToast: (msg: string) => void;
}

export const TitleBar: React.FC<TitleBarProps> = ({
  title,
  isHome,
  onBack,
  onForward,
  onOpenSettings,
  onToast,
}) => {
  return (
    <header className="titlebar">
      <div className="titlebar-left">
        <button className="titlebar-btn" title="Back" onClick={onBack}>
          <ArrowLeft size={14} />
        </button>
        <button className="titlebar-btn" title="Forward" onClick={onForward}>
          <ArrowRight size={14} />
        </button>
      </div>
      <div className="titlebar-center">
        {isHome ? <Users size={14} /> : <Compass size={14} />}
        <span>{title}</span>
      </div>
      <div className="titlebar-right">
        <button
          className="titlebar-btn"
          title="Inbox"
          onClick={() => onToast("All caught up — zero unread mentions")}
        >
          <Inbox size={14} />
        </button>
        <button
          className="titlebar-btn"
          title="Help & Shortcuts"
          onClick={onOpenSettings}
        >
          <HelpCircle size={14} />
        </button>
        <button
          className="titlebar-btn"
          title="Minimize"
          onClick={() => onToast("Window controls active inside Tauri desktop")}
        >
          <Minus size={14} />
        </button>
        <button className="titlebar-btn" title="Maximize">
          <Square size={11} />
        </button>
        <button className="titlebar-btn close" title="Close">
          <X size={14} />
        </button>
      </div>
    </header>
  );
};
