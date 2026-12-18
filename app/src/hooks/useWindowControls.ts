import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useState } from "react";
import { api } from "../services/api";

export function useWindowControls() {
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    let live = true;
    let request = 0;
    const sync = () => {
      const id = ++request;
      api.window
        .isMaximized()
        .then((value) => {
          if (live && id === request) setMaximized(value);
        })
        .catch(() => {});
    };
    sync();
    // Maximize, restore and OS snapping all resize the webview.
    window.addEventListener("resize", sync);
    return () => {
      live = false;
      window.removeEventListener("resize", sync);
    };
  }, []);

  return {
    maximized,
    minimize: () => void getCurrentWindow().minimize(),
    toggleMaximize: () => void getCurrentWindow().toggleMaximize(),
    close: () => void getCurrentWindow().close(),
  };
}
