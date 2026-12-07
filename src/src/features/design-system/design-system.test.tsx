import test from "node:test";
import assert from "node:assert/strict";

import { renderToStaticMarkup } from "react-dom/server";

import { MaestroProvider } from "../../shared/ui/index.js";

import { DesignSystemPage } from "./DesignSystemPage.js";
import { BASE_COMPONENT_INVENTORY, COMPONENT_SCENARIOS, PANEL_STATE_COVERAGE } from "./component-coverage.js";

function renderPage(): string {
  return renderToStaticMarkup(
    <MaestroProvider>
      <DesignSystemPage />
    </MaestroProvider>,
  );
}

test("TC-051 AC-01: the gallery renders every base control from the docs/28 whitelist", () => {
  const html = renderPage();
  for (const entry of BASE_COMPONENT_INVENTORY) {
    assert.ok(
      html.includes(`data-component="${entry.name}"`),
      `inventory is missing ${entry.name}`,
    );
  }
  assert.match(html, /Component Inventory/);
});

test("TC-051 AC-02: the gallery exposes one control per required panel state", () => {
  const html = renderPage();
  const buttons = [
    "Show Loading",
    "Show Empty",
    "Show Error",
    "Show Disabled",
    "Show Conflict",
    "Reset",
  ];
  for (const label of buttons) {
    assert.ok(html.includes(label), `missing state control: ${label}`);
  }
  assert.equal(PANEL_STATE_COVERAGE.length, 5);
});

test("TC-051 AC-03: the gallery renders every state tone as text plus icon, not colour alone", () => {
  const html = renderPage();
  for (const tone of ["neutral", "loading", "success", "warning", "error", "conflict", "disabled"]) {
    assert.ok(html.includes(`data-tone-sample="${tone}"`), `missing tone sample: ${tone}`);
  }
  assert.match(html, /aria-label="[^"]+: /, "status tags must carry a descriptive aria-label");
  assert.match(html, /anticon/, "status tags must carry an icon");
  assert.match(html, /role="alert"/, "the form error must be announced");
  assert.match(
    html,
    /aria-invalid="true"/,
    "the error field must say it is invalid, not only look invalid",
  );
  assert.match(
    html,
    /aria-describedby="session-name-error"/,
    "the error field must point at the message that explains it",
  );
  assert.match(
    html,
    /id="session-name-error"/,
    "the error message needs the id the field refers to",
  );
  assert.match(html, /role="group"/, "the status group needs a role for its label to apply");
});

test("TC-051 AC-04: the gallery's test matrix is the same array the runner uses", () => {
  const html = renderPage();
  for (const scenario of COMPONENT_SCENARIOS) {
    assert.ok(
      html.includes(`data-panel-state-active`),
      "the page must expose which panel state is active",
    );
    assert.ok(
      html.includes(scenario.test_name.replace(/&/g, "&amp;").replace(/</g, "&lt;")),
      `matrix row missing: ${scenario.test_name}`,
    );
  }
  assert.match(html, /Component Test Matrix/);
});

test("TC-051 boundary: the gallery never imports the prototype or a second UI library", () => {
  const html = renderPage();
  for (const foreign of ["docs/prototype", "chakra-", "MuiButton", "bootstrap"]) {
    assert.equal(html.includes(foreign), false, `gallery must not reference ${foreign}`);
  }
  assert.match(html, /@maestro\/ui/, "the page must state the single allowed import surface");
});
