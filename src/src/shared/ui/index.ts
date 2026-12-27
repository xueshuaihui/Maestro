/**
 * `@maestro/ui` — Maestro Design System entry point.
 *
 * Business code imports everything from this one specifier (docs/24 §2.4). The
 * sub-paths exist for the design-system page and for consumers that genuinely
 * need the raw surface, but `features/` should stick to the root specifier.
 */

export * from "./antd/index.js";
export * from "./maestro/index.js";
export {
  DIALOG_FOCUSABLE_SELECTOR,
  DIALOG_PRIMARY_SELECTOR,
  Dialog,
  DialogButton,
  dialogInitialFocusTarget,
  dialogKeyIntent,
  dialogReturnFocusChoice,
  type DialogButtonProps,
  type DialogInitialFocus,
  type DialogKeyInput,
  type DialogKeyIntent,
  type DialogProps,
  type DialogReturnFocus,
} from "./Dialog.js";
export {
  STATE_TONE_META,
  maestroColor,
  maestroControlHeight,
  maestroFontSize,
  maestroMotion,
  maestroRadius,
  maestroShadow,
  maestroSpacing,
  maestroThemeToken,
  type StateTone,
  type StateToneMeta,
} from "../theme/index.js";
