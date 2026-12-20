import test from "node:test";
import assert from "node:assert/strict";

import { renderToStaticMarkup } from "react-dom/server";

import { StartupCliPage } from "./StartupCliPage.js";
import {
  initialStartupScanSnapshot,
  startupScanReducer,
  type StartupScanData,
} from "./state-machine.js";
import type {
  AgentClientInstallationView,
  CliInstallationView,
  CliScanResultView,
} from "../../shared/api/ipc.js";

function data(): StartupScanData {
  const scan: CliScanResultView = {
    scan_id: "scan-1",
    state: "completed",
    cli_discovered_count: 1,
    agent_client_discovered_count: 1,
    unclassified_candidate_count: 0,
    provider_failures: [],
  };
  const cliInstallations: CliInstallationView[] = [
    {
      installation_id: "inst-1",
      cli_kind: "codex",
      display_name: "Codex CLI",
      executable_path: "C:\\tools\\codex.exe",
      fingerprint: "fp-1",
      health_state: "healthy",
      auth_state: "authenticated",
      adapter_state: "available",
      protocol_versions: ["acp/1"],
      capabilities: { code: true },
      enabled: true,
    },
  ];
  const agentClients: AgentClientInstallationView[] = [
    {
      app_installation_id: "app-1",
      client_kind: "desktop_app",
      display_name: "Doubao desktop",
      resource_kind: "desktop_app",
      bundle_or_package_id: null,
      install_path: "C:\\apps\\doubao",
      executable_path: "C:\\apps\\doubao\\doubao.exe",
      version_raw: "1.2.3",
      normalized_version: "1.2.3",
      fingerprint: "fp-2",
      discovery_state: "discovered",
      adapter_state: "available",
      capability_snapshot: { chat: true },
      discovery_sources: ["registry"],
    },
  ];
  return { scan, cliInstallations, agentClients };
}

function render(snapshot: Parameters<typeof StartupCliPage>[0]["snapshot"]): string {
  return renderToStaticMarkup(<StartupCliPage snapshot={snapshot} onRescan={() => undefined} />);
}

test("RQO920 first screen: the P00 page renders scan counters and every required field", () => {
  const html = render(
    startupScanReducer(initialStartupScanSnapshot, {
      type: "SCAN_SUCCEEDED",
      data: data(),
    }),
  );
  for (const text of [
    "启动与资源",
    "发现数",
    "可用数",
    "异常数",
    ">2<",
    "Codex CLI",
    "C:\\tools\\codex.exe",
    "Doubao desktop",
    "1.2.3",
    "registry",
    "chat",
    "healthy",
    "重新扫描",
    "完整扫描",
  ]) {
    assert.ok(html.includes(text), `startup first screen is missing ${text}`);
  }
});

test("RQO920 loading state: the page shows a scan-in-progress status", () => {
  const html = render(
    startupScanReducer(initialStartupScanSnapshot, { type: "SCAN_STARTED" }),
  );
  assert.ok(html.includes("Scanning…"));
  assert.ok(html.includes("role=\"status\""));
});

test("RQO920 empty state: zero real discoveries show No data", () => {
  const empty = data();
  const html = render(
    startupScanReducer(initialStartupScanSnapshot, {
      type: "SCAN_SUCCEEDED",
      data: {
        ...empty,
        scan: {
          ...empty.scan,
          cli_discovered_count: 0,
          agent_client_discovered_count: 0,
        },
        cliInstallations: [],
        agentClients: [],
      },
    }),
  );
  assert.ok(html.includes("No agents discovered"));
  assert.ok(html.includes(">0<"));
});

test("RQO920 error state: a real rejection renders its code and Retry action", () => {
  const html = render(
    startupScanReducer(initialStartupScanSnapshot, {
      type: "SCAN_FAILED",
      error: {
        code: "IPC_INVALID_ARGUMENT",
        message: "bad argument",
        retryable: true,
        correlation_id: "cid-1",
      },
    }),
  );
  assert.ok(html.includes("IPC_INVALID_ARGUMENT"));
  assert.ok(html.includes("bad argument"));
  assert.ok(html.includes("重新扫描"));
});

test("displays only assignable installations while counters stay real", () => {
  const sample = data();
  const disabledCli: CliInstallationView = {
    installation_id: "inst-disabled",
    cli_kind: "codex",
    display_name: "Disabled CLI",
    executable_path: "C:\\tools\\disabled.exe",
    fingerprint: "fp-disabled",
    health_state: "healthy",
    auth_state: "authenticated",
    adapter_state: "unsupported",
    protocol_versions: ["acp/1"],
    capabilities: { code: true },
    enabled: false,
  };
  const html = render(
    startupScanReducer(initialStartupScanSnapshot, {
      type: "SCAN_SUCCEEDED",
      data: {
        scan: {
          ...sample.scan,
          cli_discovered_count: 2,
          agent_client_discovered_count: 1,
        },
        cliInstallations: [...sample.cliInstallations, disabledCli],
        agentClients: sample.agentClients,
      },
    }),
  );
  // The assignable rows are still visible.
  assert.ok(html.includes("Codex CLI"));
  assert.ok(html.includes("Doubao desktop"));
  // The unassignable installation is not rendered as a table row.
  assert.ok(!html.includes("Disabled CLI"), "unassignable installation must not be displayed");
  assert.ok(!html.includes("C:\\tools\\disabled.exe"), "unassignable path must not be displayed");
  // Counters still reflect the full real scan (3 discovered, 2 available).
  assert.ok(html.includes(">3<"), "discovered counter must stay real");
  assert.ok(html.includes(">2<"), "available counter must stay real");
});
