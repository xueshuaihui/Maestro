import { useState } from "react";
import type { JSX } from "react";

import {
  Alert,
  Badge,
  Button,
  Card,
  DatePicker,
  Dialog,
  DialogButton,
  Drawer,
  Input,
  Progress,
  Select,
  Space,
  StatusTag,
  StatePanel,
  Table,
  Tabs,
  Tooltip,
  Typography,
  maestroColor,
  maestroRadius,
  maestroSpacing,
  type PanelState,
  type StateTone,
} from "@maestro/ui";

import {
  BASE_COMPONENT_INVENTORY,
  COMPONENT_SCENARIOS,
  PANEL_STATE_COVERAGE,
} from "./component-coverage.js";

const TONE_SAMPLES: readonly StateTone[] = [
  "neutral",
  "loading",
  "success",
  "warning",
  "error",
  "conflict",
  "disabled",
];

const TABLE_COLUMNS = [
  { title: "Component", dataIndex: "component", key: "component" },
  { title: "State", dataIndex: "state", key: "state" },
  { title: "Test", dataIndex: "test_name", key: "test_name" },
];

const TABLE_ROWS = COMPONENT_SCENARIOS.map((entry) => ({
  key: entry.id,
  component: entry.component,
  state: entry.state,
  test_name: entry.test_name,
}));

const DEMO_ERROR = {
  code: "IPC_INVALID_ARGUMENT",
  message: "unexpected argument diagnostic_probe for system.getStatus",
  retryable: true,
  correlation_id: "cid-design-system-demo",
} as const;

const DEMO_CONFLICT = {
  entity: "work_item",
  expected_version: "7",
  actual_version: "9",
} as const;

/**
 * The component gallery (docs/28 §5: "Storybook 或等效组件目录").
 *
 * It is a real in-app diagnostics route rather than a separate Storybook server,
 * so the client-operation verifier can reach it through the shipped Tauri build.
 * Every panel state here renders the same production components the feature pages
 * use — nothing is mocked or stubbed for display.
 */
export function DesignSystemPage(): JSX.Element {
  const [panelState, setPanelState] = useState<PanelState>("ready");
  const [modalOpen, setModalOpen] = useState(false);
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [selectValue, setSelectValue] = useState<string | undefined>();

  return (
    <section aria-label="Design System">
      <Typography.Title level={4}>Design System</Typography.Title>
      <Typography.Paragraph type="secondary">
        Maestro Design System over Ant Design v6. Base controls are imported from
        <Typography.Text code>@maestro/ui</Typography.Text>; feature code never touches antd directly.
      </Typography.Paragraph>

      <section aria-label="Design Tokens" style={{ marginTop: maestroSpacing.lg }}>
        <Typography.Title level={5}>Design Tokens</Typography.Title>
        <Space size={maestroSpacing.sm} wrap>
          {(
            [
              ["primary", maestroColor.primary],
              ["success", maestroColor.success],
              ["warning", maestroColor.warning],
              ["error", maestroColor.error],
              ["text", maestroColor.text],
              ["border", maestroColor.border],
            ] as const
          ).map(([name, value]) => (
            <span key={name} data-token={name} style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
              <span
                aria-hidden="true"
                style={{
                  width: 14,
                  height: 14,
                  borderRadius: maestroRadius.sm,
                  background: value,
                  border: `1px solid ${maestroColor.border}`,
                  display: "inline-block",
                }}
              />
              <Typography.Text type="secondary">
                {name} {value}
              </Typography.Text>
            </span>
          ))}
        </Space>
        <Typography.Paragraph type="secondary" style={{ marginTop: maestroSpacing.sm }}>
          spacing scale {maestroSpacing.xs}/{maestroSpacing.sm}/{maestroSpacing.md}/{maestroSpacing.lg}/
          {maestroSpacing.xl} px · radius {maestroRadius.sm}/{maestroRadius.base}/{maestroRadius.lg} px
        </Typography.Paragraph>
      </section>

      <section aria-label="Component Inventory" style={{ marginTop: maestroSpacing.lg }}>
        <Typography.Title level={5}>Component Inventory</Typography.Title>
        <Space size={4} wrap>
          {BASE_COMPONENT_INVENTORY.map((entry) => (
            <span key={entry.name} data-component={entry.name}>
              <Typography.Text code>{entry.name}</Typography.Text>
            </span>
          ))}
        </Space>
        <Typography.Paragraph type="secondary" style={{ marginTop: maestroSpacing.sm }}>
          {BASE_COMPONENT_INVENTORY.length} base controls, all re-exported from @maestro/ui.
        </Typography.Paragraph>
      </section>

      <section aria-label="Base Controls" style={{ marginTop: maestroSpacing.lg }}>
        <Typography.Title level={5}>Base Controls</Typography.Title>
        <Space orientation="vertical" size={maestroSpacing.md} style={{ width: "100%" }}>
          <Space wrap>
            <Button type="primary">Primary</Button>
            <Button>Default</Button>
            <Button danger>Danger</Button>
            <Button disabled>Disabled</Button>
            <Tooltip title="Tooltip on a real button">
              <Button>Hover me</Button>
            </Tooltip>
          </Space>
          <Space wrap>
            <Input placeholder="Input" style={{ width: 200 }} aria-label="Sample input" />
            <Select
              aria-label="Sample select"
              placeholder="Select"
              style={{ width: 160 }}
              value={selectValue ?? null}
              onChange={(value: string) => setSelectValue(value)}
              options={[
                { value: "doubao-desktop", label: "Doubao desktop" },
                { value: "doubao-cli", label: "doubao CLI" },
                { value: "dbx", label: "dbx" },
              ]}
            />
            <DatePicker aria-label="Sample date" />
          </Space>
          <Space wrap>
            <Button data-req="REQ-V2-24" onClick={() => setModalOpen(true)}>Open Modal</Button>
            <Button onClick={() => setDrawerOpen(true)}>Open Drawer</Button>
            <Badge count={3}>
              <Button>Badge</Button>
            </Badge>
            <Progress percent={42} size="small" style={{ width: 160 }} />
          </Space>
          <Tabs
            items={[
              { key: "tokens", label: "Tokens", children: <Typography.Text>Token tab</Typography.Text> },
              { key: "states", label: "States", children: <Typography.Text>States tab</Typography.Text> },
            ]}
          />
          <Table
            size="small"
            columns={[
              { title: "Client", dataIndex: "client", key: "client" },
              { title: "Kind", dataIndex: "kind", key: "kind" },
            ]}
            dataSource={[
              { key: "1", client: "Doubao desktop", kind: "desktop" },
              { key: "2", client: "doubao CLI", kind: "cli" },
            ]}
            pagination={false}
          />
          <Space wrap>
            <Alert type="success" showIcon title="Success alert" />
            <Alert type="info" showIcon title="Info alert" />
          </Space>
        </Space>
      </section>

      <section aria-label="Component State Matrix" style={{ marginTop: maestroSpacing.lg }}>
        <Typography.Title level={5}>Component State Matrix</Typography.Title>
        <div className="maestro-actions">
          <Button onClick={() => setPanelState("loading")}>Show Loading</Button>
          <Button onClick={() => setPanelState("empty")}>Show Empty</Button>
          <Button onClick={() => setPanelState("error")}>Show Error</Button>
          <Button onClick={() => setPanelState("disabled")}>Show Disabled</Button>
          <Button onClick={() => setPanelState("conflict")}>Show Conflict</Button>
          <Button onClick={() => setPanelState("ready")}>Reset</Button>
        </div>
        <Typography.Text type="secondary" data-panel-state-active={panelState}>
          current panel state: {panelState}
        </Typography.Text>
        <div style={{ marginTop: maestroSpacing.sm, maxWidth: 720 }}>
          <StatePanel
            state={panelState}
            {...(panelState === "empty" ? { emptyCount: 0 } : {})}
            {...(panelState === "error" ? { error: DEMO_ERROR } : {})}
            {...(panelState === "conflict" ? { conflict: DEMO_CONFLICT } : {})}
            {...(panelState === "disabled"
              ? { disabledReason: "No adapter is registered for this client in this build." }
              : {})}
            onRetry={() => setPanelState("ready")}
            onReload={() => setPanelState("ready")}
          >
            <Typography.Text>Ready content renders here.</Typography.Text>
          </StatePanel>
        </div>
      </section>

      <section aria-label="Accessibility" style={{ marginTop: maestroSpacing.lg }}>
        <Typography.Title level={5}>Accessibility</Typography.Title>
        <Space orientation="vertical" size={maestroSpacing.sm} style={{ width: "100%" }}>
          <Typography.Paragraph type="secondary" style={{ margin: 0 }}>
            Every state below is announced by text and icon as well as colour, and every control is
            reachable with Tab.
          </Typography.Paragraph>
          <Space role="group" aria-label="Status without colour" size={maestroSpacing.sm} wrap>
            {TONE_SAMPLES.map((tone) => (
              <span key={tone} data-tone-sample={tone}>
                <StatusTag tone={tone} />
              </span>
            ))}
          </Space>
          <Card size="small" title="Form error association">
            <Space orientation="vertical" size={4}>
              <Input
                id="session-name"
                aria-label="Session name"
                aria-invalid="true"
                aria-describedby="session-name-error"
                status="error"
                defaultValue=""
                placeholder="required field"
              />
              <Typography.Text
                id="session-name-error"
                type="danger"
                role="alert"
                data-form-error="session-name"
              >
                Session name is required.
              </Typography.Text>
            </Space>
          </Card>
        </Space>
      </section>

      <section aria-label="Component Test Matrix" style={{ marginTop: maestroSpacing.lg }}>
        <Typography.Title level={5}>Component Test Matrix</Typography.Title>
        <Typography.Paragraph type="secondary">
          The same array drives <Typography.Text code>pnpm --dir src run test:components</Typography.Text>;
          {COMPONENT_SCENARIOS.length} scenarios over {PANEL_STATE_COVERAGE.length} required states.
        </Typography.Paragraph>
        <Table size="small" columns={TABLE_COLUMNS} dataSource={TABLE_ROWS} pagination={false} />
      </section>

      <Dialog
        open={modalOpen}
        onClose={() => setModalOpen(false)}
        title="Sample Modal"
        footer={
          <>
            <DialogButton onClick={() => setModalOpen(false)}>Cancel</DialogButton>
            <DialogButton primary data-req="REQ-V2-24" onClick={() => setModalOpen(false)}>
              OK
            </DialogButton>
          </>
        }
      >
        <Typography.Paragraph>
          Focus moves into this dialog, cycles inside it, and returns to the trigger on Esc.
        </Typography.Paragraph>
      </Dialog>

      <Drawer title="Sample Drawer" open={drawerOpen} onClose={() => setDrawerOpen(false)}>
        <Typography.Paragraph>Drawer body.</Typography.Paragraph>
      </Drawer>
    </section>
  );
}
