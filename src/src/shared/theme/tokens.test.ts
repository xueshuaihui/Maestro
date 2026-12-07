import test from "node:test";
import assert from "node:assert/strict";

import {
  STATE_TONE_META,
  maestroColor,
  maestroMotion,
  maestroRadius,
  maestroSpacing,
  maestroThemeToken,
  type StateTone,
} from "./tokens.js";

/** The token names docs/24 §2.3 requires to exist. */
const REQUIRED_THEME_TOKENS = [
  "colorPrimary",
  "colorBgBase",
  "colorBgContainer",
  "colorBorder",
  "colorText",
  "colorTextSecondary",
  "borderRadius",
  "controlHeight",
  "fontSize",
  "boxShadow",
  "motionDurationMid",
] as const;

const HEX = /^#[0-9a-f]{6}$/i;

test("TC-051 tokens success: every token docs/24 §2.3 names is present and non-empty", () => {
  for (const key of REQUIRED_THEME_TOKENS) {
    const value = (maestroThemeToken as Record<string, unknown>)[key];
    assert.notEqual(value, undefined, `missing theme token: ${key}`);
    assert.notEqual(value, "", `empty theme token: ${key}`);
  }
  assert.equal(maestroThemeToken.colorPrimary, maestroColor.primary);
});

test("TC-051 tokens boundary: colours are literal hex, never CSS variables or named colours", () => {
  for (const [name, value] of Object.entries(maestroColor)) {
    assert.match(value, HEX, `colour ${name} must be a literal hex value`);
  }
  // A var(--x) token would render unstyled inside the WebView without a stylesheet.
  assert.doesNotMatch(maestroThemeToken.colorPrimary, /var\(/);
});

test("TC-051 tokens boundary: the spacing scale stays on the 4px grid", () => {
  for (const [name, value] of Object.entries(maestroSpacing)) {
    assert.equal(value % 4, 0, `spacing.${name} must be a multiple of 4`);
  }
  assert.ok(maestroRadius.base > maestroRadius.sm);
  assert.ok(maestroRadius.lg > maestroRadius.base);
});

test("TC-051 tokens recovery: motion durations are short, ordered and unit-bearing", () => {
  const durations = [maestroMotion.fast, maestroMotion.base, maestroMotion.slow].map((value) =>
    Number.parseFloat(value),
  );
  for (const [index, value] of durations.entries()) {
    assert.ok(Number.isFinite(value), `motion duration ${index} must parse`);
    assert.match([maestroMotion.fast, maestroMotion.base, maestroMotion.slow][index] ?? "", /^\d+(\.\d+)?s$/);
  }
  assert.deepEqual([...durations].sort((a, b) => a - b), durations);
});

test("TC-051 a11y: every state tone carries text, description and an icon, not colour alone", () => {
  const tones: readonly StateTone[] = [
    "neutral",
    "loading",
    "success",
    "warning",
    "error",
    "conflict",
    "disabled",
  ];
  assert.deepEqual(Object.keys(STATE_TONE_META).sort(), [...tones].sort());
  for (const tone of tones) {
    const meta = STATE_TONE_META[tone];
    assert.ok(meta.label.trim().length > 0, `${tone} needs a visible label`);
    assert.ok(meta.description.trim().length > 0, `${tone} needs a screen-reader description`);
    assert.ok(meta.icon.trim().length > 0, `${tone} needs an icon`);
    assert.notEqual(maestroColor[meta.colorToken], undefined, `${tone} colour must resolve`);
  }
  // Tone metadata is a static marker set: urgency is the container's job
  // (`StatePanel` renders error/conflict through antd Alert's role="alert"), so
  // no tone may claim a live-region contract it does not implement.
  assert.equal("assertive" in STATE_TONE_META.error, false);
  assert.equal("assertive" in STATE_TONE_META.conflict, false);
});
