import { useNavigate } from "react-router";
import { Button } from "../components/Button";
import { Dialog, DialogInfo } from "../components/Dialog";
import { useToast } from "../components/Toasts";
import { api } from "../services/api";
import { useStore } from "../services/store";
import type { Snapshot } from "../services/types";

export function Launch({ snapshot, gameId, onClose }: { snapshot: Snapshot; gameId: string; onClose: () => void }) {
  const navigate = useNavigate();
  const toast = useToast();
  const { run } = useStore();
  const title = (id: string) => snapshot.library.games.find((g) => g.id === id)?.title ?? "the game";
  const { launch } = snapshot;
  const connected = snapshot.headsets.paired.some((h) => h.connected);
  const hasHeadset = snapshot.headsets.paired.length > 0;

  const act = (action: () => Promise<unknown>, failure: string) => async () => {
    if (!(await run(action))) toast(failure, "error");
  };
  const stop = act(api.launch.cancel, "Couldn’t clear the session.");

  let heading = `Start ${title(gameId)}`;
  let text = connected
    ? "Unlink asks Steam to start the game. SteamVR opens with it and your Quest shows it."
    : "Your headset isn’t connected yet. You can start the game now; open Air Link on the Quest and it will join.";
  let note = connected ? "SteamVR starts together with the game." : "Unlink is waiting for your Quest.";
  let primary = { label: "Start in Steam", onClick: act(() => api.launch.start(gameId), "Steam couldn’t be reached.") as () => void };
  let secondary = { label: "Back", onClick: onClose as () => void };

  if (!hasHeadset) {
    heading = "Pair your headset";
    text = `${title(gameId)} streams to a Quest. Pair your headset first, then start the game.`;
    note = "Pairing takes about a minute.";
    primary = { label: "Open Headsets", onClick: () => navigate("/headsets", { replace: true }) };
  } else if (launch.stage === "running" && launch.gameId !== gameId) {
    heading = "Another game was started";
    text = `${title(launch.gameId)} was started from Unlink. Close it in SteamVR before starting ${title(gameId)}.`;
    note = "Unlink can’t close games; it only starts them.";
    primary = { label: "Start anyway", onClick: act(() => api.launch.start(gameId), "Steam couldn’t be reached.") as () => void };
  } else if (launch.stage === "running") {
    heading = `${title(gameId)} was started`;
    text = "Put on your Quest. If it isn’t connected, open Air Link and choose this PC.";
    note = "Close the game from SteamVR or the headset menu.";
    primary = { label: "Done", onClick: onClose };
    secondary = { label: "Clear", onClick: stop };
  }

  return (
    <Dialog label={heading} onDismiss={onClose}>
      <div className="dialog-content">
        <h2 className="dialog-title">{heading}</h2>
        <p className="dialog-text">{text}</p>
        <DialogInfo>{note}</DialogInfo>
      </div>
      <div className="dialog-buttons">
        <Button variant="light" width="block" onClick={primary.onClick}>{primary.label}</Button>
        <Button variant="ghost" onClick={secondary.onClick}>{secondary.label}</Button>
      </div>
    </Dialog>
  );
}
