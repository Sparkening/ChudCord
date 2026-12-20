import React from "react";
import { avatarColor, blobUrl, initials } from "../lib/bridge";
import type { PresenceStatus } from "../lib/types";

interface AvatarProps {
  name: string;
  seed: string;
  blobHash?: string | null;
  blobRev?: number;
  revision?: number;
  size?: number;
  status?: PresenceStatus;
  speaking?: boolean;
  borderColor?: string;
  decoration?: string | null;
}

function statusClass(status: PresenceStatus): string {
  switch (status) {
    case "Online":
      return "online";
    case "Idle":
      return "idle";
    case "DoNotDisturb":
      return "dnd";
    case "Invisible":
      return "invisible";
    default:
      return "offline";
  }
}

export const Avatar: React.FC<AvatarProps> = ({
  name,
  seed,
  blobHash,
  blobRev,
  revision,
  size = 32,
  status,
  speaking,
  borderColor,
  decoration,
}) => {
  const url = blobUrl(blobHash, blobRev ?? revision);
  const dotSize = Math.max(10, Math.round(size * 0.34));
  const hasDeco = decoration && decoration !== "none";
  return (
    <span
      className={`avatar${speaking ? " speaking" : ""}${hasDeco ? ` av-deco av-${decoration}` : ""}`}
      style={{
        width: size,
        height: size,
        fontSize: Math.max(11, Math.round(size * 0.38)),
        background: url ? "transparent" : avatarColor(seed),
      }}
    >
      {hasDeco && <span className="av-deco-ring" aria-hidden="true" />}
      {url ? <img src={url} alt={name} /> : initials(name)}
      {status && (
        <span
          className={`status-dot ${statusClass(status)}`}
          style={{
            width: dotSize,
            height: dotSize,
            borderColor: borderColor ?? "var(--bg-sidebar)",
          }}
        />
      )}
    </span>
  );
};
