/**
 * The component coverage matrix — one declaration shared by the UI and the test
 * suite (AC-02 / AC-04).
 *
 * The design-system page renders `COMPONENT_SCENARIOS` verbatim and the component
 * test registers one `test()` per entry from the same array. Neither side can
 * invent an entry: the UI cannot claim coverage the runner never executed, and
 * the runner cannot cover a state the page fails to show.
 */

/** docs/28 §2 base-control whitelist, mapped to the name `@maestro/ui` exports. */
export interface BaseComponentRef {
  readonly name: string;
  readonly export_name: string;
}

export const BASE_COMPONENT_INVENTORY: readonly BaseComponentRef[] = [
  { name: "Layout", export_name: "Layout" },
  { name: "Menu", export_name: "Menu" },
  { name: "Breadcrumb", export_name: "Breadcrumb" },
  { name: "Button", export_name: "Button" },
  { name: "Input", export_name: "Input" },
  { name: "Select", export_name: "Select" },
  { name: "Form", export_name: "Form" },
  { name: "Table", export_name: "Table" },
  { name: "Tree", export_name: "Tree" },
  { name: "Tabs", export_name: "Tabs" },
  { name: "Modal", export_name: "Modal" },
  { name: "Drawer", export_name: "Drawer" },
  { name: "Dropdown", export_name: "Dropdown" },
  { name: "Tooltip", export_name: "Tooltip" },
  { name: "Tag", export_name: "Tag" },
  { name: "Badge", export_name: "Badge" },
  { name: "Alert", export_name: "Alert" },
  { name: "Progress", export_name: "Progress" },
  { name: "Empty", export_name: "Empty" },
  { name: "Skeleton", export_name: "Skeleton" },
  { name: "Result", export_name: "Result" },
  { name: "DatePicker", export_name: "DatePicker" },
  { name: "Notification", export_name: "notification" },
  { name: "Message", export_name: "message" },
];

/** The five panel states AC-02 requires on key pages. */
export const PANEL_STATE_COVERAGE = ["loading", "empty", "error", "disabled", "conflict"] as const;

export type CoveredState = "default" | (typeof PANEL_STATE_COVERAGE)[number];

export interface ComponentScenario {
  /** Stable id used to look up the renderer in the test file. */
  readonly id: string;
  readonly component: string;
  readonly state: CoveredState;
  /** The test name registered by the runner and shown in the UI matrix. */
  readonly test_name: string;
}

export const COMPONENT_SCENARIOS: readonly ComponentScenario[] = [
  {
    id: "button-default",
    component: "Button",
    state: "default",
    test_name: "TC-051 component: Button renders a real antd button with theme tokens",
  },
  {
    id: "input-default",
    component: "Input",
    state: "default",
    test_name: "TC-051 component: Input renders an accessible textbox",
  },
  {
    id: "form-error",
    component: "Form",
    /**
     * The generic `error` shape asserts an Alert panel, which a form is not; the
     * error specifics live in this scenario's assertion block instead. The five
     * required panel states are carried by the StatePanel scenarios below.
     */
    state: "default",
    test_name: "TC-051 component: Form error state is legible through its label and error classes",
  },
  {
    id: "table-default",
    component: "Table",
    state: "default",
    test_name: "TC-051 component: Table renders a real header with scoped column cells",
  },
  {
    id: "state-panel-loading",
    component: "StatePanel",
    state: "loading",
    test_name: "TC-051 component: StatePanel loading shows skeleton and announces politely",
  },
  {
    id: "state-panel-empty",
    component: "StatePanel",
    state: "empty",
    test_name: "TC-051 component: StatePanel empty shows the real Empty component and zero count",
  },
  {
    id: "state-panel-error",
    component: "StatePanel",
    state: "error",
    test_name: "TC-051 component: StatePanel error renders four fields and fails closed without a payload",
  },
  {
    id: "state-panel-disabled",
    component: "StatePanel",
    state: "disabled",
    test_name: "TC-051 component: StatePanel disabled marks aria-disabled and disables its action",
  },
  {
    id: "state-panel-conflict",
    component: "StatePanel",
    state: "conflict",
    test_name: "TC-051 component: StatePanel conflict shows version mismatch and a recovery action",
  },
  {
    id: "status-tag-non-color",
    component: "StatusTag",
    state: "default",
    test_name: "TC-051 component: StatusTag carries icon, text and aria-label, not colour alone",
  },
  {
    id: "agent-client-card-unassignable",
    component: "AgentClientCard",
    state: "disabled",
    test_name: "TC-051 component: AgentClientCard states why a client is not assignable",
  },
  {
    id: "modal-drawer-overlay",
    component: "Modal",
    state: "default",
    test_name: "TC-051 component: overlay controls keep dialog semantics when closed",
  },
];

export const COMPONENT_SCENARIO_IDS: readonly string[] = COMPONENT_SCENARIOS.map((entry) => entry.id);
