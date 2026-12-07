import test from "node:test";
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join, relative } from "node:path";

import * as maestroUi from "../index.js";
import { BASE_COMPONENT_INVENTORY } from "../../../features/design-system/component-coverage.js";

/**
 * Files allowed to touch `antd` at runtime. Everything else must import from
 * `@maestro/ui` / `@maestro/ui/antd` (AC-01, docs/24 §2.4).
 */
const ANTD_RUNTIME_ALLOWLIST = new Set([
  join("src", "shared", "ui", "antd", "surface.ts"),
  join("src", "shared", "ui", "antd", "provider.tsx"),
]);

/** Type-only imports are inert at runtime, so the theme binder may use them. */
const ANTD_TYPE_ONLY_ALLOWLIST = new Set([join("src", "shared", "theme", "light.ts")]);

const SOURCE_ROOT = "src";

/**
 * Blanks out comments while preserving line breaks, so prose that *mentions* the
 * library specifier cannot be mistaken for an import statement.
 */
function stripComments(source: string): string {
  return source
    .replace(/\/\*[\s\S]*?\*\//g, (block) => block.replace(/[^\n]/g, " "))
    .replace(/\/\/[^\n]*/g, "");
}

function walk(dir: string): string[] {
  const out: string[] = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const absolute = join(dir, entry.name);
    if (entry.isDirectory()) {
      out.push(...walk(absolute));
      continue;
    }
    if (entry.name.endsWith(".ts") || entry.name.endsWith(".tsx")) out.push(absolute);
  }
  return out;
}

interface ImportHit {
  readonly file: string;
  readonly line: number;
  readonly specifier: string;
  readonly typeOnly: boolean;
}

const LIBRARY = "(?:antd|@ant-design\\/icons)";
const SPECIFIER = new RegExp(`from[ \\t]+["'](${LIBRARY}[^"']*)["']`);
const STATEMENT_START = /^[ \t]*(?:import|export)\b/;
const TYPE_STATEMENT_START = /^[ \t]*(?:import|export)[ \t]+type\b/;

/**
 * Import shapes that never spell `from "…"`. A guard that only knows about the
 * `from` clause is bypassed the moment someone writes a single quote, a bare
 * side-effect import, a `require()` or a dynamic `import()`.
 */
const BARE_FORMS: ReadonlyArray<{ readonly label: string; readonly pattern: RegExp }> = [
  {
    label: "side-effect import",
    pattern: new RegExp(`^[ \\t]*import[ \\t]*["'](${LIBRARY}[^"']*)["']`),
  },
  { label: "require()", pattern: new RegExp(`\\brequire\\([ \\t]*["'](${LIBRARY}[^"']*)["']`) },
  {
    label: "dynamic import()",
    pattern: new RegExp(`\\bimport\\([ \\t]*["'](${LIBRARY}[^"']*)["']`),
  },
];

/**
 * Finds library imports by anchoring on the `from "…"` clause and walking back to
 * the statement head. Scanning for the head first would let one statement's head
 * capture a later statement's specifier across a multi-line block.
 */
function antdImports(): ImportHit[] {
  const hits: ImportHit[] = [];
  for (const absolute of walk(SOURCE_ROOT)) {
    const file = relative(".", absolute);
    const lines = stripComments(readFileSync(absolute, "utf8")).split("\n");
    for (const [index, line] of lines.entries()) {
      const match = SPECIFIER.exec(line);
      if (match === null || match[1] === undefined) continue;
      let start = index;
      for (let back = index; back >= Math.max(0, index - 30); back -= 1) {
        const candidate = lines[back] ?? "";
        if (STATEMENT_START.test(candidate)) {
          start = back;
          break;
        }
      }
      hits.push({
        file,
        line: start + 1,
        specifier: match[1],
        typeOnly: TYPE_STATEMENT_START.test(lines[start] ?? ""),
      });
    }
  }
  return hits;
}

test("TC-051 AC-01: every base control docs/28 §2 lists is exported by @maestro/ui", () => {
  for (const entry of BASE_COMPONENT_INVENTORY) {
    const exported = (maestroUi as Record<string, unknown>)[entry.export_name];
    assert.notEqual(exported, undefined, `${entry.name} is not exported by @maestro/ui`);
  }
  assert.ok(BASE_COMPONENT_INVENTORY.length >= 24);
});

test("TC-051 AC-01: the design system exposes the provider and the business components", () => {
  for (const name of ["MaestroProvider", "StatePanel", "StatusTag", "AgentClientCard"]) {
    assert.equal(typeof (maestroUi as Record<string, unknown>)[name], "function", `@maestro/ui must export ${name}`);
  }
});

test("TC-051 AC-01 boundary: no feature file imports antd or icons at runtime", () => {
  const violations = antdImports().filter(
    (hit) => !hit.typeOnly && !ANTD_RUNTIME_ALLOWLIST.has(hit.file),
  );
  assert.deepEqual(
    violations.map((hit) => `${hit.file}:${hit.line} -> ${hit.specifier}`),
    [],
    "feature code must import @maestro/ui instead of the raw library",
  );
});

test("TC-051 AC-01 recovery: type-only library imports stay within the documented boundary", () => {
  // Type imports are erased at runtime, so the two boundary files may use them
  // freely; anything else must not reach into antd's type space either.
  const allowed = new Set([...ANTD_RUNTIME_ALLOWLIST, ...ANTD_TYPE_ONLY_ALLOWLIST]);
  const strayTypeImports = antdImports().filter((hit) => hit.typeOnly && !allowed.has(hit.file));
  assert.deepEqual(
    strayTypeImports.map((hit) => `${hit.file}:${hit.line}`),
    [],
    "only the antd boundary and the theme binder may import antd types",
  );
});

test("TC-051 AC-01 success: the raw antd surface is reachable through the documented allowlist", () => {
  const hits = antdImports();
  assert.ok(hits.length > 0, "expected at least the allowlisted antd imports to exist");
  const files = new Set(hits.map((hit) => hit.file));
  for (const allowed of ANTD_RUNTIME_ALLOWLIST) {
    assert.ok(files.has(allowed), `${allowed} should be the runtime antd boundary but has no import`);
  }
});

test("TC-051 AC-01 boundary: no import shape other than `from` reaches the library", () => {
  // The `from "…"` scanner cannot see bare side-effect imports, require() or
  // dynamic import(), so those forms are checked separately instead of being
  // implicitly trusted.
  const violations: string[] = [];
  for (const absolute of walk(SOURCE_ROOT)) {
    const file = relative(".", absolute);
    const lines = stripComments(readFileSync(absolute, "utf8")).split("\n");
    for (const [index, line] of lines.entries()) {
      for (const { label, pattern } of BARE_FORMS) {
        const match = pattern.exec(line);
        if (match === null) continue;
        if (!ANTD_RUNTIME_ALLOWLIST.has(file)) {
          violations.push(`${file}:${index + 1} -> ${label} ${match[1]}`);
        }
      }
    }
  }
  assert.deepEqual(violations, [], "the library must only be reached through the allowlist");
});
