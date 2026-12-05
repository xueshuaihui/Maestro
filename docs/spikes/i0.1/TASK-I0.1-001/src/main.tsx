import React from "react";
import ReactDOM from "react-dom/client";

import App from "./App";
import { registerDefaultAdapters } from "./lib/defaultAdapters";
import "./styles.css";

const adapters = registerDefaultAdapters();
console.info(`[harness] scenario adapters registered: ${adapters.join(", ")}`);

const container = document.getElementById("root");
if (container === null) {
  throw new Error("#root container missing from index.html");
}

ReactDOM.createRoot(container).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
