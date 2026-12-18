import { useEffect, useState } from "react";
import { api } from "../services/api";

const cache = new Map<string, Promise<string | null>>();

/** Cover art Steam keeps on this PC; null while loading or when there is none. */
export function useGameArt(id: string | undefined, hero = false): string | null {
  const [art, setArt] = useState<string | null>(null);
  useEffect(() => {
    setArt(null);
    if (!id) return;
    const key = `${id}:${hero}`;
    let pending = cache.get(key);
    if (!pending) {
      pending = api.library.art(id, hero).catch(() => null);
      cache.set(key, pending);
    }
    let live = true;
    void pending.then((a) => live && setArt(a));
    return () => {
      live = false;
    };
  }, [id, hero]);
  return art;
}
