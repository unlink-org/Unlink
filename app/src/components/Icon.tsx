import type { CSSProperties } from "react";
import category from "../assets/icon-category.svg";
import check from "../assets/icon-check.svg";
import close from "../assets/icon-close.svg";
import headset from "../assets/icon-headset.svg";
import home from "../assets/icon-home.svg";
import info from "../assets/icon-info.svg";
import library from "../assets/icon-library.svg";
import maximize from "../assets/icon-maximize.svg";
import microphone from "../assets/icon-microphone.svg";
import minimize from "../assets/icon-minimize.svg";
import refresh from "../assets/icon-refresh.svg";
import restore from "../assets/icon-restore.svg";
import search from "../assets/icon-search.svg";
import settings from "../assets/icon-settings.svg";
import warning from "../assets/icon-warning.svg";
import wifi from "../assets/icon-wifi.svg";

const icons = {
  category, check, close, headset, home, info, library, maximize,
  microphone, minimize, refresh, restore, search, settings, warning, wifi,
};

export type IconName = keyof typeof icons;

/** SVG from the design, painted in `currentColor` through a CSS mask. */
export function Icon({ name, size, className }: { name: IconName; size?: number; className?: string }) {
  const style = { "--icon": `url("${icons[name]}")`, width: size, height: size } as CSSProperties;
  return <span aria-hidden className={className ? `icon ${className}` : "icon"} style={style} />;
}
