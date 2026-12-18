import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from "react";
import { api } from "./api";
import type { Snapshot } from "./types";

interface Store {
  snapshot: Snapshot | null;
  error: string | null;
  clearError: () => void;
  /** Runs a mutating service call, then re-reads backend state. Resolves to false on failure. */
  run: (action: () => Promise<unknown>) => Promise<boolean>;
}

const StoreContext = createContext<Store | null>(null);

export function StoreProvider({ children }: { children: ReactNode }) {
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [error, setError] = useState<string | null>(null);

  const reload = useCallback(async () => {
    setSnapshot(await api.snapshot());
  }, []);

  const run = useCallback(
    async (action: () => Promise<unknown>) => {
      try {
        setError(null);
        await action();
        await reload();
        return true;
      } catch (e) {
        setError(String(e));
        return false;
      }
    },
    [reload],
  );

  useEffect(() => {
    reload().catch((e) => setError(String(e)));
  }, [reload]);

  // The engine runs on its own thread: look again every second, and quicker while pairing.
  const pairing = snapshot?.headsets.pairing.stage !== "idle";
  useEffect(() => {
    const timer = window.setInterval(() => {
      reload().catch((e) => setError(String(e)));
    }, pairing ? 400 : 1000);
    return () => window.clearInterval(timer);
  }, [pairing, reload]);

  const value = useMemo<Store>(
    () => ({ snapshot, error, run, clearError: () => setError(null) }),
    [snapshot, error, run],
  );
  return <StoreContext.Provider value={value}>{children}</StoreContext.Provider>;
}

export function useStore(): Store {
  const store = useContext(StoreContext);
  if (!store) throw new Error("useStore must be used inside StoreProvider");
  return store;
}
