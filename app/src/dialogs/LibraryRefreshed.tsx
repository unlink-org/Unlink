import { Button } from "../components/Button";
import { Dialog } from "../components/Dialog";

export function LibraryRefreshed({ onClose }: { onClose: () => void }) {
  return (
    <Dialog label="Library refreshed" onDismiss={onClose}>
      <div className="dialog-content">
        <h2 className="dialog-title">Library refreshed</h2>
        <p className="dialog-text">
          Unlink read your Steam library folders again. Games installed or removed in Steam show up here.
        </p>
      </div>
      <div className="dialog-buttons">
        <Button variant="light" width="block" onClick={onClose}>Done</Button>
        <Button variant="ghost" onClick={onClose}>Back</Button>
      </div>
    </Dialog>
  );
}
