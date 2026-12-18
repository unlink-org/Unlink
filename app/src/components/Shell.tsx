import { motion } from "motion/react";
import type { ReactNode } from "react";
import { useNavigate } from "react-router";
import logo from "../assets/logo-wide.png";
import { useWindowDrag } from "../hooks/useWindowDrag";
import { pill } from "../motion/presets";
import { Icon, type IconName } from "./Icon";
import { useStageScale } from "./Stage";
import { useToast } from "./Toasts";
import { CONTROLS_INSET, WindowControls } from "./WindowControls";

const NAV: { path: string; label: string; icon: IconName }[] = [
  { path: "/", label: "Overview", icon: "home" },
  { path: "/headsets", label: "Headsets", icon: "headset" },
  { path: "/library", label: "Library", icon: "library" },
  { path: "/settings", label: "Settings", icon: "settings" },
];

function activeIndex(path: string) {
  if (path.startsWith("/headsets")) return 1;
  if (path.startsWith("/library") || path.startsWith("/games") || path.startsWith("/search")) return 2;
  if (path.startsWith("/settings")) return 3;
  return 0;
}

export function Shell({
  path,
  query,
  onQuery,
  children,
}: {
  path: string;
  query: string;
  onQuery: (q: string) => void;
  children: ReactNode;
}) {
  const navigate = useNavigate();
  const drag = useWindowDrag();
  const scale = useStageScale();
  const toast = useToast();
  const active = activeIndex(path);

  return (
    <>
      <div className="drag-strip" onMouseDown={drag} />
      <img className="brand" src={logo} alt="Unlink" draggable={false} />

      <nav className="sidebar" aria-label="Main">
        {/* Items have a fixed stride, so the shared pill is a pure translate. */}
        <motion.span className="nav-pill" initial={false} animate={{ y: active * 56 }} transition={pill} />
        {NAV.map((item, i) => (
          <button
            key={item.path}
            type="button"
            className={i === active ? "nav-item active" : "nav-item"}
            aria-current={i === active ? "page" : undefined}
            onClick={() => navigate(item.path)}
          >
            <Icon name={item.icon} />
            <span>{item.label}</span>
          </button>
        ))}
      </nav>

      <form className="search" role="search" style={{ right: CONTROLS_INSET / scale }} onSubmit={(e) => e.preventDefault()}>
        <Icon name="search" />
        <input
          type="search"
          placeholder="Search"
          aria-label="Search your library"
          value={query}
          onChange={(e) => onQuery(e.target.value)}
          onKeyDown={(e) => e.key === "Escape" && onQuery("")}
        />
        <button
          type="button"
          className="icon-btn"
          aria-label="Voice search"
          onClick={() => toast("Voice search isn’t available yet.")}
        >
          <Icon name="microphone" />
        </button>
      </form>

      <WindowControls />

      {children}
    </>
  );
}
