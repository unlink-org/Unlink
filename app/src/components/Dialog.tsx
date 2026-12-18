import { motion } from "motion/react";
import { useEffect, useRef, type ReactNode } from "react";
import { timing } from "../motion/presets";
import { Icon } from "./Icon";

/** In-window modal matching the setup, pairing, launch and refresh frames. */
export function Dialog({
  label,
  variant = "art",
  onDismiss,
  children,
}: {
  label: string;
  variant?: "art" | "pairing";
  onDismiss: () => void;
  children: ReactNode;
}) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const previous = document.activeElement as HTMLElement | null;
    ref.current?.focus();
    return () => previous?.focus?.();
  }, []);

  return (
    <motion.div
      className="overlay"
      initial={{ opacity: 0 }}
      animate={{ opacity: 1, transition: timing.base }}
      exit={{ opacity: 0, transition: timing.fast }}
      onKeyDown={(e) => e.key === "Escape" && onDismiss()}
    >
      <div className="overlay-scrim" onClick={onDismiss} />
      <motion.div
        ref={ref}
        tabIndex={-1}
        role="dialog"
        aria-modal="true"
        aria-label={label}
        className={variant === "pairing" ? "dialog pairing" : "dialog"}
        style={{ outline: "none" }}
        initial={{ y: 12, scale: 0.98 }}
        animate={{ y: 0, scale: 1, transition: timing.slow }}
        exit={{ y: 8, scale: 0.98, transition: timing.fast }}
      >
        {variant === "art" && <div className="dialog-art" />}
        {children}
      </motion.div>
    </motion.div>
  );
}

export function DialogInfo({ children }: { children: ReactNode }) {
  return (
    <div className="info">
      <Icon name="info" />
      <span>{children}</span>
    </div>
  );
}
