/**
 * Maestro light workbench tokens (docs/24 §2.3).
 *
 * Only the token object is exported; features must not override antd internals.
 */
export const maestroThemeToken = {
  colorPrimary: "#2f6feb",
  colorBgBase: "#ffffff",
  colorBgContainer: "#ffffff",
  colorBorder: "#e3e8ef",
  colorText: "#1f2937",
  colorTextSecondary: "#5b6472",
  borderRadius: 6,
  controlHeight: 32,
  fontSize: 14,
  boxShadow: "0 1px 2px rgba(16, 24, 40, 0.06)",
  motionDurationMid: "0.2s",
} as const;

export const maestroSpacing = {
  xs: 4,
  sm: 8,
  md: 16,
  lg: 24,
} as const;
