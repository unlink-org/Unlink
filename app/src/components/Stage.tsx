import { createContext, useContext, useEffect, useState, type ReactNode } from "react";

const DESIGN_WIDTH = 1728;
const DESIGN_HEIGHT = 1117;

function measure() {
  const scale = Math.min(window.innerWidth / DESIGN_WIDTH, window.innerHeight / DESIGN_HEIGHT);
  return { scale, width: window.innerWidth / scale, height: window.innerHeight / scale };
}

const ScaleContext = createContext(1);
/** Window pixels per design pixel. */
export const useStageScale = () => useContext(ScaleContext);

/**
 * Lays the app out in the design's own pixel units and scales it uniformly to
 * the window. Space beyond the design's aspect ratio goes to the fluid layout.
 */
export function Stage({ children }: { children: ReactNode }) {
  const [size, setSize] = useState(measure);
  useEffect(() => {
    const onResize = () => {
      if (window.innerWidth > 0 && window.innerHeight > 0) setSize(measure());
    };
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, []);
  return (
    <ScaleContext.Provider value={size.scale}>
      <div className="stage" style={{ width: size.width, height: size.height, zoom: size.scale }}>
        {children}
      </div>
    </ScaleContext.Provider>
  );
}
