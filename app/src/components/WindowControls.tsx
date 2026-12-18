import { createPortal } from "react-dom";
import { useWindowControls } from "../hooks/useWindowControls";
import { Icon } from "./Icon";
import { useStageScale } from "./Stage";

/** Space the controls take at the right of the search row, in window pixels. */
export const CONTROLS_INSET = 16 + 3 * 36 + 2 * 4 + 16;
/** Vertical centre of the search bar in the design (top 33, height 48). */
const SEARCH_CENTER = 57;

/**
 * Minimize, maximize/restore and close. Drawn at native size outside the
 * scaled stage so they stay crisp and easy to hit at any window size.
 */
export function WindowControls() {
  const controls = useWindowControls();
  const scale = useStageScale();
  return createPortal(
    <div className="wc" style={{ top: SEARCH_CENTER * scale - 18 }}>
      <button type="button" aria-label="Minimize" onClick={controls.minimize}>
        <Icon name="minimize" />
      </button>
      <button
        type="button"
        aria-label={controls.maximized ? "Restore" : "Maximize"}
        onClick={controls.toggleMaximize}
      >
        <Icon name={controls.maximized ? "restore" : "maximize"} />
      </button>
      <button type="button" className="close" aria-label="Close" onClick={controls.close}>
        <Icon name="close" />
      </button>
    </div>,
    document.body,
  );
}
