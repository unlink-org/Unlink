import { useEffect, useState } from "react";
import { useNavigate } from "react-router";
import { Button } from "../components/Button";
import { Dialog, DialogInfo } from "../components/Dialog";
import { useToast } from "../components/Toasts";
import { api } from "../services/api";
import { useStore } from "../services/store";
import type { Snapshot } from "../services/types";

/** Waits for the headset, then shows the code: the only actions are Continue and Cancel. */
export function Pairing({ snapshot, onClose }: { snapshot: Snapshot; onClose: () => void }) {
  const navigate = useNavigate();
  const toast = useToast();
  const { run } = useStore();
  const [answered, setAnswered] = useState(false);
  const { pairing } = snapshot.headsets;
  const { engine } = snapshot;
  const code = pairing.stage === "awaitingConfirmation" ? pairing.code : null;
  const paired = snapshot.headsets.paired.length > 0;

  // The code was accepted and the pairing is stored.
  const done = answered && paired && pairing.stage === "idle";
  useEffect(() => {
    if (!done) return;
    void run(() => api.setup.setStep(1));
    toast("Headset paired.", "success");
    navigate("/headsets", { replace: true });
  }, [done]); // eslint-disable-line react-hooks/exhaustive-deps

  async function confirm() {
    if (!code) return;
    // Continue means "yes, this matches the Quest": the backend checks the code it was given.
    if (await run(() => api.headsets.confirmPairing(code))) setAnswered(true);
    else toast("That didn’t work. Cancel and try again.", "error");
  }

  async function cancel() {
    await run(api.headsets.cancelPairing);
    onClose();
  }

  const failed = engine.phase === "stopped" && !paired ? (engine.error ?? "Pairing stopped before it finished.") : null;

  return (
    <Dialog label="Pair headset" variant="pairing" onDismiss={cancel}>
      <div className="dialog-content">
        <h2 className="dialog-title">{code ? "Pairing code" : failed ? "Pairing stopped" : "Waiting for your Quest"}</h2>
        <p className="code pulse" aria-label="Pairing code">{code ?? "—"}</p>
      </div>
      <p className="pair-text">
        {code ? (
          <>
            Is this the code shown on the Quest?
            <br />
            If so, press continue.
          </>
        ) : failed ? (
          failed
        ) : (
          <>
            On the Quest: Quick Settings → Quest Link (Air Link),
            <br />
            then choose this PC and select Pair.
          </>
        )}
      </p>
      <DialogInfo>Only continue when the code on your Quest and on this PC match.</DialogInfo>
      <div className="dialog-buttons">
        <Button variant="light" width="block" disabled={!code || answered} onClick={confirm}>
          Continue
        </Button>
        <Button variant="ghost" onClick={cancel}>Cancel</Button>
      </div>
    </Dialog>
  );
}
