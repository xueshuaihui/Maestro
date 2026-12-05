import React from "react";
import ReactDOM from "react-dom/client";

import App from "./App";
import { registerBuiltinAdapters } from "./lib/defaultAdapters";
import { discoverSpikeAdapters } from "./lib/discovery";
import { tauriHost } from "./lib/tauriHost";
import "./styles.css";

const builtin = registerBuiltinAdapters();
console.info(`[harness] built-in scenario adapters: ${builtin.join(", ")}`);

// DOC-044 §9: other spike tasks are discovered from their own write scope, so
// adding one never requires a source edit here.
void discoverSpikeAdapters(tauriHost)
  .then((outcome) => {
    console.info(
      `[harness] spike root ${outcome.root} (${outcome.source}): registered [${outcome.registered.join(", ")}] ` +
        `rejected=${outcome.rejected.length} skipped=${outcome.skipped.length}`,
    );
    for (const rejection of outcome.rejected) {
      console.warn(`[harness] descriptor rejected ${rejection.path}: ${rejection.error}`);
    }
  })
  .catch((cause: unknown) => {
    console.warn(`[harness] spike root discovery failed: ${String(cause)}`);
  });

const container = document.getElementById("root");
if (container === null) {
  throw new Error("#root container missing from index.html");
}

ReactDOM.createRoot(container).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
