import type { JSX } from "react";

import { Card, Space, Tag, Typography } from "../antd/index.js";
import type { StateTone } from "../../theme/index.js";
import { StatusTag } from "./status-tag.js";

export interface AgentClientCardProps {
  readonly name: string;
  readonly kind: string;
  readonly version: string;
  readonly path: string;
  readonly state: StateTone;
  readonly capabilities: readonly string[];
  readonly assignable: boolean;
}

/**
 * A sample business component (docs/28 §4): the shape every client surface will
 * use once TASK-I1.1-009 lands the real discovery data.
 *
 * `assignable=false` renders an explicit Unavailable state rather than hiding the
 * card, so an operator can see *why* a client cannot take work.
 */
export function AgentClientCard({
  name,
  kind,
  version,
  path,
  state,
  capabilities,
  assignable,
}: AgentClientCardProps): JSX.Element {
  return (
    <Card size="small" title={name} data-assignable={String(assignable)}>
      <Space orientation="vertical" size={4}>
        <Space size={4} wrap>
          <StatusTag tone={state} />
          <Tag>{kind}</Tag>
          <Typography.Text type="secondary">v{version}</Typography.Text>
        </Space>
        <Typography.Text code copyable={{ text: path }}>
          {path}
        </Typography.Text>
        <Space size={4} wrap>
          {capabilities.map((capability) => (
            <Tag key={capability} color="blue">
              {capability}
            </Tag>
          ))}
        </Space>
        <Typography.Text type={assignable ? "success" : "secondary"}>
          {assignable ? "Assignable" : "Not assignable — no adapter registered"}
        </Typography.Text>
      </Space>
    </Card>
  );
}
