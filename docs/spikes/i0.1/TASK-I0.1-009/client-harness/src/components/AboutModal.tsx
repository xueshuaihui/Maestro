import type { ReactElement } from "react";

import { formatBuildBadge, formatBuildDetail, type BuildInfo } from "../lib/buildInfo";

export function AboutModal({
  info,
  onClose,
}: {
  info: BuildInfo | null;
  onClose: () => void;
}): ReactElement {
  return (
    <div className="modal-backdrop" role="dialog" aria-modal="true" aria-label="About Maestro Spike Harness">
      <div className="modal">
        <h2>About Maestro Spike Harness</h2>
        {info === null ? (
          <p className="muted">Reading build identity from the running process…</p>
        ) : (
          <>
            <p className="about-badge">{formatBuildBadge(info)}</p>
            <pre className="about-detail">{formatBuildDetail(info)}</pre>
          </>
        )}
        <p className="muted small">
          Spike build. Ad-hoc signed, not notarized. Production Maestro.app (com.maestro.desktop) is never touched.
        </p>
        <div className="modal-actions">
          <button type="button" className="btn btn-primary" onClick={onClose} autoFocus>
            Close
          </button>
        </div>
      </div>
    </div>
  );
}
