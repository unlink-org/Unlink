import { getCurrentWindow } from "@tauri-apps/api/window";
import { useCallback, type MouseEvent } from "react";

const INTERACTIVE =
  "a, button, input, select, textarea, label, summary, [role], [tabindex], [contenteditable], [data-no-drag]";

/**
 * `onMouseDown` handler for the empty part of the top bar. Drags explicitly
 * instead of using `data-tauri-drag-region`, so a double-click never maximizes.
 */
export function useWindowDrag() {
  return useCallback((e: MouseEvent<HTMLElement>) => {
    if (e.button !== 0 || e.detail > 1) return;
    const target = e.target as Element;
    const hit = target.closest(INTERACTIVE);
    if (hit && e.currentTarget.contains(hit) && hit !== e.currentTarget) return;
    e.preventDefault();
    void getCurrentWindow().startDragging();
  }, []);
}
