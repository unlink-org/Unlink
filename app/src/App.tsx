import { AnimatePresence, MotionConfig, motion } from "motion/react";
import { useEffect, useState, type ReactNode } from "react";
import { HashRouter, matchPath, useLocation, useNavigate } from "react-router";
import { Button } from "./components/Button";
import { Icon } from "./components/Icon";
import { Shell } from "./components/Shell";
import { Stage } from "./components/Stage";
import { ToastProvider } from "./components/Toasts";
import { Forget } from "./dialogs/Forget";
import { Launch } from "./dialogs/Launch";
import { LibraryRefreshed } from "./dialogs/LibraryRefreshed";
import { Pairing } from "./dialogs/Pairing";
import { Setup } from "./dialogs/Setup";
import { screen } from "./motion/presets";
import { GameDetail } from "./screens/GameDetail";
import { Headsets } from "./screens/Headsets";
import { Home } from "./screens/Home";
import { Library } from "./screens/Library";
import { Search } from "./screens/Search";
import { Settings } from "./screens/Settings";
import { StoreProvider, useStore } from "./services/store";
import type { Snapshot } from "./services/types";

function dialogFor(pathname: string, snapshot: Snapshot, from: string, close: () => void): ReactNode {
  const launch = matchPath("/launch/:id", pathname);
  if (launch?.params.id) return <Launch key="launch" snapshot={snapshot} gameId={launch.params.id} onClose={close} />;
  const forget = matchPath("/forget/:id", pathname);
  if (forget?.params.id) return <Forget key="forget" snapshot={snapshot} id={forget.params.id} onClose={close} />;
  if (pathname === "/setup") return <Setup key="setup" snapshot={snapshot} from={from} onClose={close} />;
  if (pathname === "/pairing") return <Pairing key="pairing" snapshot={snapshot} onClose={close} />;
  if (pathname === "/library-refreshed") return <LibraryRefreshed key="refreshed" onClose={close} />;
  return null;
}

function screenFor(path: string, snapshot: Snapshot): { key: string; page: ReactNode } {
  if (path.startsWith("/library")) return { key: "library", page: <Library snapshot={snapshot} path={path} /> };
  if (path.startsWith("/games/")) return { key: path, page: <GameDetail snapshot={snapshot} path={path} /> };
  if (path === "/headsets") return { key: path, page: <Headsets snapshot={snapshot} /> };
  if (path === "/settings") return { key: path, page: <Settings snapshot={snapshot} /> };
  return { key: "/", page: <Home snapshot={snapshot} /> };
}

function Main() {
  const { snapshot, error, run } = useStore();
  const location = useLocation();
  const navigate = useNavigate();
  const [query, setQuery] = useState("");
  // Navigating anywhere (sidebar, a result) leaves search.
  const [lastPath, setLastPath] = useState(location.pathname);
  if (lastPath !== location.pathname) {
    setLastPath(location.pathname);
    setQuery("");
  }

  // First start: walk the user through setup once, by itself.
  const needsSetup = snapshot !== null && !snapshot.settings.onboarded;
  useEffect(() => {
    if (needsSetup && location.pathname === "/") navigate("/setup", { replace: true, state: { from: "/" } });
  }, [needsSetup, location.pathname, navigate]);

  if (!snapshot) {
    return error ? (
      <div className="fallback" role="alert">
        <Icon name="warning" />
        <h1 className="h2">Unlink isn’t responding</h1>
        <p className="body">The app couldn’t reach its background service.</p>
        <Button variant="dark" icon="refresh" onClick={() => void run(async () => {})}>Try again</Button>
      </div>
    ) : null;
  }

  // Dialog routes render on top of the screen they were opened from.
  const from = (location.state as { from?: string } | null)?.from ?? "/";
  const close = () => navigate(from, { replace: true });
  const dialog = dialogFor(location.pathname, snapshot, from, close);
  const path = dialog ? from : location.pathname;
  const searching = query.trim() !== "";
  const { key, page } = searching
    ? { key: "search", page: <Search snapshot={snapshot} query={query} onClear={() => setQuery("")} /> }
    : screenFor(path, snapshot);

  return (
    <Shell path={searching ? "/search" : path} query={query} onQuery={setQuery}>
      <AnimatePresence mode="wait" initial={false}>
        <motion.main key={key} className="content" inert={!!dialog} variants={screen} initial="initial" animate="animate" exit="exit">
          {page}
        </motion.main>
      </AnimatePresence>
      <AnimatePresence>{dialog}</AnimatePresence>
    </Shell>
  );
}

export function App() {
  return (
    <MotionConfig reducedMotion="user">
      <StoreProvider>
        <HashRouter>
          <Stage>
            <ToastProvider>
              <Main />
            </ToastProvider>
          </Stage>
        </HashRouter>
      </StoreProvider>
    </MotionConfig>
  );
}
