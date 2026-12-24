import React from "react";
import { createRoot } from "react-dom/client";
import { invoke as tauriInvoke } from "@tauri-apps/api/core";

import { App } from "./app/App.js";
import { createIpcClient, type InvokeFn } from "./shared/api/ipc.js";
import "@xyflow/react/dist/style.css";
import "./app/styles.css";

const invoke: InvokeFn = (command, args) => tauriInvoke(command, args);
const client = createIpcClient(invoke);

const container = document.getElementById("root");
if (container === null) throw new Error("root element is missing");

createRoot(container).render(
  <React.StrictMode>
    <App client={client} />
  </React.StrictMode>,
);
