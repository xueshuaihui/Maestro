import test from "node:test";
import assert from "node:assert/strict";

import type { ReactElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";

import {
  AgentClientCard,
  Button,
  Drawer,
  Form,
  Input,
  Modal,
  StatusTag,
  StatePanel,
  Table,
} from "../../shared/ui/index.js";

import {
  BASE_COMPONENT_INVENTORY,
  COMPONENT_SCENARIOS,
  PANEL_STATE_COVERAGE,
  type CoveredState,
} from "./component-coverage.js";

const COLLAPSED = {
  code: "IPC_INVALID_ARGUMENT",
  message: "unexpected argument diagnostic_probe for system.getStatus",
  retryable: true,
  correlation_id: "cid-0123456789abcdef-1",
} as const;

const CONFLICT = {
  entity: "work_item",
  version_expected: "7",
  version_actual: "9",
} as const;

/**
 * One renderer per matrix id. A missing renderer fails the matrix check below
 * rather than silently skipping a scenario.
 */
const RENDERERS: Record<string, () => ReactElement> = {
  "button-default": () => <Button type="primary">确定</Button>,
  "input-default": () => <Input aria-label="Session name" placeholder="Session name" />,
  "form-error": () => (
    <Form layout="vertical">
      <Form.Item
        name="sessionName"
        label="Session name"
        validateStatus="error"
        help="Session name is required."
      >
        <Input aria-label="Session name" />
      </Form.Item>
    </Form>
  ),
  "table-default": () => (
    <Table
      size="small"
      pagination={false}
      columns={[
        { title: "Client", dataIndex: "client", key: "client" },
        { title: "Kind", dataIndex: "kind", key: "kind" },
      ]}
      dataSource={[{ key: "1", client: "Doubao desktop", kind: "desktop" }]}
    />
  ),
  "state-panel-loading": () => <StatePanel state="loading" />,
  "state-panel-empty": () => <StatePanel state="empty" emptyCount={0} />,
  "state-panel-error": () => <StatePanel state="error" error={COLLAPSED} onRetry={() => {}} />,
  "state-panel-disabled": () => (
    <StatePanel
      state="disabled"
      disabledReason="No adapter is registered for this client."
      onRetry={() => {}}
    />
  ),
  "state-panel-conflict": () => (
    <StatePanel
      state="conflict"
      conflict={{ entity: CONFLICT.entity, expected_version: CONFLICT.version_expected, actual_version: CONFLICT.version_actual }}
      onReload={() => {}}
    />
  ),
  "status-tag-non-color": () => <StatusTag tone="error" />,
  "agent-client-card-unassignable": () => (
    <AgentClientCard
      name="Doubao desktop"
      kind="desktop"
      version="1.2.0"
      path="C:\\Program Files\\Doubao\\Doubao.exe"
      state="disabled"
      capabilities={["scan"]}
      assignable={false}
    />
  ),
  "modal-drawer-overlay": () => (
    <>
      <Button>Open Modal</Button>
      <Modal title="Sample Modal" open={false}>
        body
      </Modal>
      <Drawer title="Sample Drawer" open={false}>
        body
      </Drawer>
    </>
  ),
};

/** Scenarios whose real judgement is a negative one. */
const SPECIAL_ASSERTIONS: Record<string, (html: string) => void> = {
  "table-default": (html) => {
    assert.match(html, /<th[^>]*scope="col"/, "a real table header must scope its column cells");
    assert.match(html, /ant-table-row/, "a real body row must render");
  },
  "form-error": (html) => {
    assert.match(html, /ant-form-item-has-error/, "the item must be in the error state");
    assert.match(html, /ant-input-status-error/, "the field must carry the error status");
    assert.match(html, /<label[^>]*>Session name<\/label>/, "the field must keep a readable label");
    assert.match(html, /<label[^>]*for="sessionName"/, "the label must point at its field");
    assert.match(html, /id="sessionName"/, "the field needs the id the label refers to");
    assert.match(
      html,
      /aria-describedby="sessionName_help"/,
      "the field must be associated with the help text that explains the error",
    );
    // antd only sets aria-invalid from real validation errors (`meta.errors`), not
    // from a statically styled `validateStatus`. A field styled red that was never
    // validated is not an invalid field, so asserting aria-invalid here would be
    // asserting a lie — the product-owned error field in DesignSystemPage carries
    // it explicitly and design-system.test.tsx guards that.
    assert.doesNotMatch(
      html,
      /aria-invalid="true"/,
      "an unvalidated field must not claim to be invalid",
    );
  },
  "modal-drawer-overlay": (html) => {
    assert.doesNotMatch(html, /role="dialog"/, "a closed overlay must not stay in the a11y tree");
    assert.doesNotMatch(html, /ant-modal-wrap/, "a closed modal must not render its wrapper");
  },
};
/** State-specific structural expectations, independent of any one component. */
function assertStateShape(html: string, state: CoveredState, id: string): void {
  switch (state) {
    case "loading":
      assert.match(html, /ant-skeleton/, `${id}: loading must render a real skeleton`);
      assert.match(html, /Loading…/, `${id}: loading must show the literal Loading… text`);
      assert.match(html, /role="status"/, `${id}: loading must expose role=status`);
      assert.match(html, /aria-live="polite"/, `${id}: loading must be announced politely`);
      break;
    case "empty":
      assert.match(html, /ant-empty/, `${id}: empty must render the real Empty component`);
      assert.match(html, /No data/, `${id}: empty must state No data`);
      assert.match(html, /count 0/, `${id}: empty must report the real count, not a fake row`);
      // antd's Empty ships an SVG whose <title> repeats the description, so the
      // text necessarily appears twice. What must not happen is the panel adding
      // its own copy of the label next to the component's — that is what a screen
      // reader reads twice in a live region.
      assert.equal(
        (html.match(/ant-empty-description/g) ?? []).length,
        1,
        `${id}: the panel must not duplicate the empty label`,
      );
      assert.equal(
        (html.match(/data-empty-count/g) ?? []).length,
        1,
        `${id}: the count must be rendered once`,
      );
      break;
    case "error":
      assert.match(html, /ant-alert-error/, `${id}: error must render an error alert`);
      for (const field of ["code", "message", "retryable", "correlation_id"]) {
        assert.match(html, new RegExp(`${field}</dt>`), `${id}: error must carry ${field}`);
      }
      break;
    case "disabled":
      assert.match(html, /aria-disabled|disabled/, `${id}: disabled must be a real disabled affordance`);
      break;
    case "conflict":
      assert.match(html, /Conflict/, `${id}: conflict must state Conflict`);
      assert.match(html, /VERSION_CONFLICT/, `${id}: conflict must carry a stable error code`);
      break;
    case "default":
      assert.match(html, /ant-/, `${id}: a rendered antd control must carry an ant- class`);
      break;
  }
}

test("TC-051 AC-04: the coverage matrix and the renderers describe the same scenarios", () => {
  const ids = COMPONENT_SCENARIOS.map((entry) => entry.id);
  assert.equal(new Set(ids).size, ids.length, "scenario ids must be unique");
  for (const id of ids) {
    assert.notEqual(RENDERERS[id], undefined, `scenario ${id} has no renderer`);
  }
  for (const id of Object.keys(RENDERERS)) {
    assert.ok(ids.includes(id), `renderer ${id} is not declared in the matrix`);
  }
});

test("TC-051 AC-04: the matrix covers every required panel state and names are comparable", () => {
  const states = new Set(COMPONENT_SCENARIOS.map((entry) => entry.state));
  for (const state of PANEL_STATE_COVERAGE) {
    assert.ok(states.has(state), `matrix is missing the ${state} state`);
  }
  const names = COMPONENT_SCENARIOS.map((entry) => entry.test_name);
  assert.equal(new Set(names).size, names.length, "test names must be unique for verbatim comparison");
  for (const name of names) {
    assert.match(name, /^TC-051 component: /, `test name must carry the TC-051 marker: ${name}`);
  }
  const inventory = new Set(BASE_COMPONENT_INVENTORY.map((entry) => entry.name));
  const known = new Set([...inventory, "StatePanel", "StatusTag", "AgentClientCard"]);
  for (const entry of COMPONENT_SCENARIOS) {
    assert.ok(known.has(entry.component), `${entry.component} is not a declared component`);
  }
});

for (const scenario of COMPONENT_SCENARIOS) {
  test(scenario.test_name, () => {
    const renderer = RENDERERS[scenario.id];
    assert.notEqual(renderer, undefined, `missing renderer for ${scenario.id}`);
    if (renderer === undefined) return;

    const html = renderToStaticMarkup(renderer());
    assert.ok(html.length > 0, `${scenario.id}: rendered nothing`);

    // No second UI library may appear: AC-01 requires one component system.
    for (const foreign of ["chakra-", "MuiButton", "bootstrap", "tailwind"]) {
      assert.equal(html.includes(foreign), false, `${scenario.id}: foreign UI library marker ${foreign}`);
    }

    assertStateShape(html, scenario.state, scenario.id);
    SPECIAL_ASSERTIONS[scenario.id]?.(html);
  });
}

test("TC-051 recovery: an error panel without a payload fails closed instead of showing success", () => {
  const html = renderToStaticMarkup(<StatePanel state="error" />);
  assert.match(html, /PANEL_STATE_INCOMPLETE/, "missing payload must surface a stable code");
  assert.match(html, /fail|error/i, "the panel must still read as a failure");
});

test("TC-051 boundary: an unknown disabled reason still renders an explicit unavailable state", () => {
  const html = renderToStaticMarkup(<StatePanel state="disabled" />);
  assert.match(html, /Unavailable/, "disabled must state Unavailable in words");
  assert.match(html, /aria-disabled="true"/, "the container must be marked aria-disabled");
});
