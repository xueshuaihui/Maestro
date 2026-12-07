/**
 * Maestro design tokens — the single source of truth for the light workbench
 * (docs/24 §2.3, docs/28 §3).
 *
 * This module is deliberately free of antd imports so it can be asserted in a
 * plain Node test and consumed by any renderer. The antd binding lives in
 * `light.ts`.
 */

/** Brand and semantic colours. Semantic colours only ever express state. */
export const maestroColor = {
  primary: "#2f6feb",
  primaryHover: "#4a82f0",
  primaryActive: "#1f5ad4",
  primarySoft: "#eaf1fe",
  bgBase: "#ffffff",
  bgLayout: "#f7f9fc",
  bgContainer: "#ffffff",
  bgSubtle: "#f2f5f9",
  border: "#e3e8ef",
  borderStrong: "#cfd6e0",
  text: "#1f2937",
  textSecondary: "#5b6472",
  textTertiary: "#8a929f",
  success: "#1f9254",
  warning: "#b7791f",
  error: "#c0392b",
  info: "#2f6feb",
} as const;

/** 4 px scale, per docs/28 §3. */
export const maestroSpacing = {
  xs: 4,
  sm: 8,
  md: 16,
  lg: 24,
  xl: 32,
} as const;

export const maestroRadius = {
  sm: 4,
  base: 6,
  lg: 8,
} as const;

export const maestroFontSize = {
  sm: 12,
  base: 14,
  lg: 16,
  title: 20,
} as const;

export const maestroControlHeight = 32;

export const maestroShadow = {
  /** Cards use a restrained edge, not a drop shadow. */
  card: "0 1px 2px rgba(16, 24, 40, 0.06)",
  overlay: "0 8px 24px rgba(16, 24, 40, 0.12)",
} as const;

export const maestroMotion = {
  fast: "0.1s",
  base: "0.2s",
  slow: "0.3s",
} as const;

/**
 * The subset antd's ThemeConfig understands, kept flat for a one-line handover
 * in `light.ts`.
 */
export const maestroThemeToken = {
  colorPrimary: maestroColor.primary,
  colorInfo: maestroColor.info,
  colorSuccess: maestroColor.success,
  colorWarning: maestroColor.warning,
  colorError: maestroColor.error,
  colorBgBase: maestroColor.bgBase,
  colorBgLayout: maestroColor.bgLayout,
  colorBgContainer: maestroColor.bgContainer,
  colorBorder: maestroColor.border,
  colorBorderSecondary: maestroColor.border,
  colorText: maestroColor.text,
  colorTextSecondary: maestroColor.textSecondary,
  colorTextTertiary: maestroColor.textTertiary,
  borderRadius: maestroRadius.base,
  borderRadiusSM: maestroRadius.sm,
  borderRadiusLG: maestroRadius.lg,
  controlHeight: maestroControlHeight,
  fontSize: maestroFontSize.base,
  boxShadow: maestroShadow.card,
  boxShadowSecondary: maestroShadow.overlay,
  motionDurationMid: maestroMotion.base,
  wireframe: false,
} as const;

/**
 * Every state the UI may present, and how it is expressed without relying on
 * colour alone (docs/24 §8: "状态不只依赖颜色").
 *
 * `icon` is a stable identifier, not a component, so this module stays free of
 * React. `status-tag.tsx` maps it to a real `@ant-design/icons` component.
 */
export type StateTone =
  | "neutral"
  | "loading"
  | "success"
  | "warning"
  | "error"
  | "conflict"
  | "disabled";

/**
 * Per-tone metadata. Deliberately carries no `aria-live`/urgency flag: a tone is
 * a static marker (a table cell, a badge) and turning every marker into a live
 * region would make screen readers re-announce unchanged rows. Urgency belongs to
 * the container that knows something changed — `StatePanel` renders error and
 * conflict through antd `Alert`, which already exposes `role="alert"`.
 */
export interface StateToneMeta {
  /** Visible text; the primary non-colour channel. */
  readonly label: string;
  /** Accessible description appended to the label for screen readers. */
  readonly description: string;
  /** Stable icon identifier resolved by `StatusTag`. */
  readonly icon: "minus" | "loading" | "check" | "warning" | "error" | "conflict" | "disabled";
  readonly colorToken: keyof typeof maestroColor;
}

export const STATE_TONE_META: Readonly<Record<StateTone, StateToneMeta>> = {
  neutral: {
    label: "Pending",
    description: "idle, no result yet",
    icon: "minus",
    colorToken: "textSecondary",
  },
  loading: {
    label: "Loading…",
    description: "work in progress",
    icon: "loading",
    colorToken: "info",
  },
  success: {
    label: "Ready",
    description: "operation succeeded",
    icon: "check",
    colorToken: "success",
  },
  warning: {
    label: "Attention",
    description: "needs attention but not failing",
    icon: "warning",
    colorToken: "warning",
  },
  error: {
    label: "Error",
    description: "operation failed",
    icon: "error",
    colorToken: "error",
  },
  conflict: {
    label: "Conflict",
    description: "version mismatch, refresh required",
    icon: "conflict",
    colorToken: "warning",
  },
  disabled: {
    label: "Unavailable",
    description: "capability not available in this build",
    icon: "disabled",
    colorToken: "textTertiary",
  },
};
