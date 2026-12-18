import { AnimatePresence, motion } from "motion/react";
import { createContext, useCallback, useContext, useRef, useState, type ReactNode } from "react";
import { timing } from "../motion/presets";
import { Icon } from "./Icon";

type Kind = "info" | "success" | "error";
type Push = (message: string, kind?: Kind) => void;

const ToastContext = createContext<Push>(() => {});
const ICONS = { info: "info", success: "check", error: "warning" } as const;

export function ToastProvider({ children }: { children: ReactNode }) {
  const [items, setItems] = useState<{ id: number; message: string; kind: Kind }[]>([]);
  const next = useRef(0);
  const dismiss = useCallback((id: number) => setItems((all) => all.filter((t) => t.id !== id)), []);
  const push = useCallback<Push>(
    (message, kind = "info") => {
      const id = ++next.current;
      setItems((all) => [...all.slice(-2), { id, message, kind }]);
      window.setTimeout(() => dismiss(id), 4000);
    },
    [dismiss],
  );

  return (
    <ToastContext.Provider value={push}>
      {children}
      <div className="toasts" aria-live="polite">
        <AnimatePresence initial={false}>
          {items.map((t) => (
            <motion.button
              key={t.id}
              type="button"
              className="toast"
              initial={{ opacity: 0, y: 12 }}
              animate={{ opacity: 1, y: 0, transition: timing.base }}
              exit={{ opacity: 0, y: 6, transition: timing.fast }}
              onClick={() => dismiss(t.id)}
            >
              <Icon name={ICONS[t.kind]} />
              <span>{t.message}</span>
            </motion.button>
          ))}
        </AnimatePresence>
      </div>
    </ToastContext.Provider>
  );
}

export const useToast = () => useContext(ToastContext);
