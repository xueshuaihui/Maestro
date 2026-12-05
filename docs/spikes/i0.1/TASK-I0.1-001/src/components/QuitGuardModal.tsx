import type { ReactElement } from "react";

export function QuitGuardModal({
  onCancel,
  onKeepBackground,
  onStopAndQuit,
}: {
  onCancel: () => void;
  onKeepBackground: () => void;
  onStopAndQuit: () => void;
}): ReactElement {
  return (
    <div
      className="modal-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label="Active task is running"
      data-testid="quit-guard"
    >
      <div className="modal">
        <h2>Active task is running</h2>
        <p>
          The simulated active task is still marked as running. Quitting now would stop it. Choose what should
          happen to the task and to the daemon.
        </p>
        <ul className="steps">
          <li>Cancel — nothing changes, the app and the daemon keep running.</li>
          <li>Keep running in background — the window hides, the daemon keeps its pid.</li>
          <li>Stop task and quit — the daemon is stopped and the app exits.</li>
        </ul>
        <div className="modal-actions">
          <button type="button" className="btn" onClick={onCancel} autoFocus>
            Cancel
          </button>
          <button type="button" className="btn" onClick={onKeepBackground}>
            Keep running in background
          </button>
          <button type="button" className="btn btn-danger" onClick={onStopAndQuit}>
            Stop task and quit
          </button>
        </div>
      </div>
    </div>
  );
}
