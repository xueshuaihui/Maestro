import { useEffect, useId, useRef } from "react";
import type { ButtonHTMLAttributes, JSX, ReactNode, RefObject } from "react";
import { createPortal } from "react-dom";

/**
 * REQ-V2-24: keyboard-reachable dialog (docs/04 §9, prototype `#modal`).
 *
 * Open -> focus moves into the dialog (`[data-autofocus]` first, then the
 * primary action `.mf .btn.pri`, then the first focusable control); Escape
 * closes; Enter fires the primary action (except inside a textarea, where
 * Enter keeps its newline meaning); Tab / Shift+Tab cycle inside the dialog;
 * closing returns focus to the element that opened it. No external dependency
 * beyond React is used here.
 */

/** Controls the dialog treats as tabbable (same order as the prototype). */
export const DIALOG_FOCUSABLE_SELECTOR =
  'button:not([disabled]),input:not([disabled]),select:not([disabled]),textarea:not([disabled]),a[href],[tabindex]:not([tabindex="-1"])';

/** The primary action of a dialog footer, per the prototype `.mf .btn.pri`. */
export const DIALOG_PRIMARY_SELECTOR = ".mf .btn.pri, .btn.pri";

/** Click targets remembered as the "trigger" when a click opens a dialog. */
const DIALOG_TRIGGER_SELECTOR = "button,[role='button'],a[href],input,select,textarea,[tabindex]";

export type DialogKeyIntent = "close" | "primary" | "trap-next" | "trap-prev" | "ignore";

export interface DialogKeyInput {
  readonly key: string;
  readonly shiftKey?: boolean;
  readonly metaKey?: boolean;
  readonly ctrlKey?: boolean;
  /** Lower-cased tag name of the keydown target. */
  readonly targetTag: string;
  /** Whether the dialog currently exposes an enabled primary action. */
  readonly hasPrimary: boolean;
  /** Whether the active element is the first focusable control in the dialog. */
  readonly atFirst: boolean;
  /** Whether the active element is the last focusable control in the dialog. */
  readonly atLast: boolean;
}

/**
 * Pure key decision table, shared with the unit tests and the launch guard.
 * Mirrors the prototype keydown handler in `maestro_v6_demo.html`.
 */
export function dialogKeyIntent(input: DialogKeyInput): DialogKeyIntent {
  if (input.key === "Escape") return "close";
  if (input.key === "Enter" && !input.metaKey && !input.ctrlKey) {
    if (input.targetTag === "textarea") return "ignore";
    return input.hasPrimary ? "primary" : "ignore";
  }
  if (input.key === "Tab") {
    if (input.shiftKey && input.atFirst) return "trap-prev";
    if (!input.shiftKey && input.atLast) return "trap-next";
  }
  return "ignore";
}

export type DialogInitialFocus = "autofocus" | "primary" | "control" | "dialog";

/**
 * Open-focus priority from the prototype `focusFirstIn`:
 * `[data-autofocus]` -> `.mf .btn.pri` -> first control -> the dialog itself.
 * (`initialFocusRef` is an explicit override checked before this table.)
 */
export function dialogInitialFocusTarget(input: {
  readonly hasAutofocus: boolean;
  readonly hasPrimary: boolean;
  readonly hasControl: boolean;
}): DialogInitialFocus {
  if (input.hasAutofocus) return "autofocus";
  if (input.hasPrimary) return "primary";
  if (input.hasControl) return "control";
  return "dialog";
}

export type DialogReturnFocus = "active" | "trigger" | "none";

/**
 * Close-focus priority: the trigger that opened the dialog comes first, because
 * WebKit does not focus a button clicked with the mouse or pressed through AX,
 * so `document.activeElement` may still be some earlier control. When no click
 * trigger was observed (programmatic open), fall back to the active element
 * when it is neither `body` nor inside the dialog.
 */
export function dialogReturnFocusChoice(input: {
  readonly hasActive: boolean;
  readonly activeIsBody: boolean;
  readonly activeInDialog: boolean;
  readonly hasTrigger: boolean;
}): DialogReturnFocus {
  if (input.hasTrigger) return "trigger";
  if (input.hasActive && !input.activeIsBody && !input.activeInDialog) return "active";
  return "none";
}

/**
 * WebKit does not focus a button clicked with the mouse, so the element that
 * opened the dialog is remembered on capture-phase click as a fallback for
 * focus restoration (the prototype's `lastClickEl`).
 */
let lastTriggerElement: HTMLElement | null = null;
if (typeof document !== "undefined") {
  document.addEventListener(
    "click",
    (event) => {
      const target = event.target;
      if (!(target instanceof Element)) return;
      const candidate = target.closest(DIALOG_TRIGGER_SELECTOR);
      lastTriggerElement = candidate instanceof HTMLElement ? candidate : null;
    },
    true,
  );
}

function focusableWithin(dialog: HTMLElement): HTMLElement[] {
  return Array.from(dialog.querySelectorAll<HTMLElement>(DIALOG_FOCUSABLE_SELECTOR));
}

function primaryWithin(dialog: HTMLElement): HTMLElement | null {
  const primary = dialog.querySelector<HTMLElement>(DIALOG_PRIMARY_SELECTOR);
  if (!primary) return null;
  if (primary instanceof HTMLButtonElement && primary.disabled) return null;
  if (primary.getAttribute("aria-disabled") === "true") return null;
  return primary;
}

function focusInitial(dialog: HTMLElement, explicit: HTMLElement | null): void {
  const candidates = {
    autofocus: dialog.querySelector<HTMLElement>("[data-autofocus]"),
    primary: primaryWithin(dialog),
    control: dialog.querySelector<HTMLElement>("input,select,textarea,button"),
  };
  const pick =
    explicit ??
    (() => {
      switch (
        dialogInitialFocusTarget({
          hasAutofocus: candidates.autofocus !== null,
          hasPrimary: candidates.primary !== null,
          hasControl: candidates.control !== null,
        })
      ) {
        case "autofocus":
          return candidates.autofocus;
        case "primary":
          return candidates.primary;
        case "control":
          return candidates.control;
        default:
          return null;
      }
    })();
  try {
    if (pick) pick.focus();
    else dialog.focus();
  } catch {
    // Focus is unavailable in detached or non-interactive documents.
  }
}

function restoreFocus(target: HTMLElement | null): void {
  if (!target || !target.isConnected) return;
  try {
    target.focus();
  } catch {
    // Focus restoration is best-effort; the dialog state is already closed.
  }
}

export interface DialogProps {
  readonly open: boolean;
  readonly onClose: () => void;
  /** Title rendered in the `.mh` header and used as the accessible name. */
  readonly title?: ReactNode;
  /** Explicit accessible name; overrides `title` for `aria-label`. */
  readonly ariaLabel?: string;
  readonly children?: ReactNode;
  /** Footer content; put the primary action last with `<DialogButton primary>`. */
  readonly footer?: ReactNode;
  /** Prototype `.modal.wide` (820px instead of 640px). */
  readonly wide?: boolean;
  /** Element id; defaults to `modal` (the prototype anchor `#modal`). */
  readonly id?: string;
  readonly className?: string;
  /** Optional focus target; otherwise `[data-autofocus]` / primary / first control. */
  readonly initialFocusRef?: RefObject<HTMLElement | null>;
  readonly dataReq?: string;
}

/**
 * Accessible modal dialog. Rendered into `document.body` in the browser and
 * inline in server-side markup tests (there is no portal target there).
 */
export function Dialog({
  open,
  onClose,
  title,
  ariaLabel,
  children,
  footer,
  wide = false,
  id = "modal",
  className,
  initialFocusRef,
  dataReq = "REQ-V2-24",
}: DialogProps): JSX.Element | null {
  const dialogRef = useRef<HTMLDivElement>(null);
  const returnFocusRef = useRef<HTMLElement | null>(null);
  const onCloseRef = useRef(onClose);
  onCloseRef.current = onClose;
  const titleId = useId();
  const accessibleLabel = ariaLabel ?? (typeof title === "string" ? title : undefined);

  useEffect(() => {
    if (!open) return;
    const dialog = dialogRef.current;
    if (!dialog) return;

    const active = document.activeElement;
    const activeElement = active instanceof HTMLElement ? active : null;
    const returnChoice = dialogReturnFocusChoice({
      hasActive: activeElement !== null,
      activeIsBody: activeElement === document.body,
      activeInDialog: activeElement !== null && dialog.contains(activeElement),
      hasTrigger: lastTriggerElement !== null,
    });
    returnFocusRef.current =
      returnChoice === "active" ? activeElement : returnChoice === "trigger" ? lastTriggerElement : null;
    focusInitial(dialog, initialFocusRef?.current ?? null);

    const handleKeyDown = (event: KeyboardEvent): void => {
      const focusables = focusableWithin(dialog);
      const target = event.target as HTMLElement | null;
      const intent = dialogKeyIntent({
        key: event.key,
        shiftKey: event.shiftKey,
        metaKey: event.metaKey,
        ctrlKey: event.ctrlKey,
        targetTag: target?.tagName.toLowerCase() ?? "",
        hasPrimary: primaryWithin(dialog) !== null,
        atFirst: focusables[0] === document.activeElement,
        atLast: focusables[focusables.length - 1] === document.activeElement,
      });
      if (intent === "close") {
        event.preventDefault();
        onCloseRef.current();
        return;
      }
      if (intent === "primary") {
        const primary = primaryWithin(dialog);
        if (primary) {
          event.preventDefault();
          primary.click();
        }
        return;
      }
      if (intent === "trap-next" && focusables.length > 0) {
        event.preventDefault();
        focusables[0]?.focus();
        return;
      }
      if (intent === "trap-prev" && focusables.length > 0) {
        event.preventDefault();
        focusables[focusables.length - 1]?.focus();
      }
    };

    document.addEventListener("keydown", handleKeyDown, true);
    return () => {
      document.removeEventListener("keydown", handleKeyDown, true);
      const back = returnFocusRef.current;
      returnFocusRef.current = null;
      restoreFocus(back);
    };
  }, [open, initialFocusRef]);

  if (!open) return null;

  const markup = (
    <div className="mask">
      <div
        ref={dialogRef}
        id={id}
        className={`modal${wide ? " wide" : ""}${className ? ` ${className}` : ""}`}
        role="dialog"
        aria-modal="true"
        aria-label={accessibleLabel}
        aria-labelledby={accessibleLabel === undefined && title !== undefined ? titleId : undefined}
        tabIndex={-1}
        data-req={dataReq}
      >
        {title !== undefined && (
          <div className="mh">
            <h3 id={titleId}>{title}</h3>
          </div>
        )}
        <div className="mb">{children}</div>
        {footer !== undefined && <div className="mf">{footer}</div>}
      </div>
    </div>
  );

  if (typeof document === "undefined") return markup;
  return createPortal(markup, document.body);
}

export interface DialogButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  /** Marks this button as the dialog primary action (`.btn.pri`). */
  readonly primary?: boolean;
  readonly danger?: boolean;
}

/** Footer button with the prototype class contract (`.btn` / `.btn.pri`). */
export function DialogButton({
  primary = false,
  danger = false,
  className,
  type = "button",
  ...rest
}: DialogButtonProps): JSX.Element {
  const classes = ["btn", primary ? "pri" : "", danger ? "danger" : "", className ?? ""]
    .filter(Boolean)
    .join(" ");
  return <button type={type} className={classes} {...rest} />;
}
