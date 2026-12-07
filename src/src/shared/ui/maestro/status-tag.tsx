import type { JSX } from "react";

import {
  CheckCircleOutlined,
  CloseCircleOutlined,
  InfoCircleOutlined,
  LoadingOutlined,
  MinusCircleOutlined,
  StopOutlined,
  SyncOutlined,
  Tag,
  WarningOutlined,
} from "../antd/index.js";
import { STATE_TONE_META, maestroColor, type StateTone } from "../../theme/index.js";

const TONE_ICON = {
  minus: MinusCircleOutlined,
  loading: LoadingOutlined,
  check: CheckCircleOutlined,
  warning: WarningOutlined,
  error: CloseCircleOutlined,
  conflict: SyncOutlined,
  disabled: StopOutlined,
} as const;

export interface StatusTagProps {
  readonly tone: StateTone;
  /** Overrides the tone's default visible label; the tone still drives icon+colour. */
  readonly label?: string;
}

/**
 * A state badge that never relies on colour alone (docs/24 §8).
 *
 * Three channels carry the same information: an icon, the visible text, and an
 * `aria-label` that spells the meaning out for screen readers. A colour-blind or
 * grayscale view still separates every state.
 */
export function StatusTag({ tone, label }: StatusTagProps): JSX.Element {
  const meta = STATE_TONE_META[tone];
  const Icon = TONE_ICON[meta.icon];
  const text = label ?? meta.label;

  return (
    <Tag
      color={maestroColor[meta.colorToken]}
      icon={<Icon aria-hidden="true" />}
      aria-label={`${text}: ${meta.description}`}
      data-state-tone={tone}
    >
      {text}
    </Tag>
  );
}

/** Re-exported for consumers building their own status affordances. */
export { InfoCircleOutlined };
