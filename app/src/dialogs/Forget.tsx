import { Button } from "../components/Button";
import { Dialog, DialogInfo } from "../components/Dialog";
import { useToast } from "../components/Toasts";
import { api } from "../services/api";
import { useStore } from "../services/store";
import type { Snapshot } from "../services/types";

export function Forget({ snapshot, id, onClose }: { snapshot: Snapshot; id: string; onClose: () => void }) {
  const toast = useToast();
  const { run } = useStore();
  const name = snapshot.headsets.paired.find((h) => h.id === id)?.name ?? "this headset";

  async function forget() {
    const ok = await run(() => api.headsets.forget());
    toast(ok ? "Headset forgotten." : "Couldn’t forget the headset.", ok ? "success" : "error");
    onClose();
  }

  return (
    <Dialog label="Forget headset" onDismiss={onClose}>
      <div className="dialog-content">
        <h2 className="dialog-title">Forget {name}?</h2>
        <p className="dialog-text">It will be disconnected from this PC. You’ll need to compare a new code to pair it again.</p>
        <DialogInfo>This removes the stored pairing from this PC. Remove the PC from the headset’s Air Link list too if you want it gone there.</DialogInfo>
      </div>
      <div className="dialog-buttons">
        <Button variant="light" width="block" onClick={forget}>Forget headset</Button>
        <Button variant="ghost" onClick={onClose}>Cancel</Button>
      </div>
    </Dialog>
  );
}
