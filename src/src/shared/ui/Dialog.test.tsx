import test from "node:test";
import assert from "node:assert/strict";

import { renderToStaticMarkup } from "react-dom/server";

import {
  Dialog,
  DialogButton,
  dialogInitialFocusTarget,
  dialogKeyIntent,
  dialogReturnFocusChoice,
} from "./Dialog.js";

const baseKey = {
  shiftKey: false,
  metaKey: false,
  ctrlKey: false,
  targetTag: "button",
  hasPrimary: true,
  atFirst: false,
  atLast: false,
} as const;

test("REQ-V2-24 Dialog: closed renders nothing, open renders the prototype #modal contract", () => {
  assert.equal(
    renderToStaticMarkup(<Dialog open={false} onClose={() => {}} title="Sample Modal" />),
    "",
    "a closed dialog must not stay in the accessibility tree",
  );

  const html = renderToStaticMarkup(
    <Dialog
      open
      onClose={() => {}}
      title="Sample Modal"
      footer={
        <>
          <DialogButton>Cancel</DialogButton>
          <DialogButton primary data-req="REQ-V2-24">
            OK
          </DialogButton>
        </>
      }
    >
      <p>body</p>
    </Dialog>,
  );
  assert.match(html, /<div class="mask"><div id="modal" class="modal" role="dialog" aria-modal="true" aria-label="Sample Modal" tabindex="-1" data-req="REQ-V2-24">/);
  assert.match(html, /<div class="mh"><h3[^>]*>Sample Modal<\/h3><\/div>/);
  assert.match(html, /<div class="mb"><p>body<\/p><\/div>/);
  assert.match(html, /<div class="mf"><button type="button" class="btn">Cancel<\/button><button type="button" class="btn pri" data-req="REQ-V2-24">OK<\/button><\/div>/);
});

test("REQ-V2-24 DialogButton: default type=button and danger/primary classes", () => {
  assert.equal(renderToStaticMarkup(<DialogButton>Cancel</DialogButton>), '<button type="button" class="btn">Cancel</button>');
  assert.equal(
    renderToStaticMarkup(
      <DialogButton primary danger>
        Delete
      </DialogButton>,
    ),
    '<button type="button" class="btn pri danger">Delete</button>',
  );
});

test("REQ-V2-24 打开即入焦点: [data-autofocus] -> primary -> first control -> dialog", () => {
  assert.equal(
    dialogInitialFocusTarget({ hasAutofocus: true, hasPrimary: true, hasControl: true }),
    "autofocus",
  );
  assert.equal(
    dialogInitialFocusTarget({ hasAutofocus: false, hasPrimary: true, hasControl: true }),
    "primary",
  );
  assert.equal(
    dialogInitialFocusTarget({ hasAutofocus: false, hasPrimary: false, hasControl: true }),
    "control",
  );
  assert.equal(
    dialogInitialFocusTarget({ hasAutofocus: false, hasPrimary: false, hasControl: false }),
    "dialog",
  );
});

test("REQ-V2-24 Esc 关闭: Escape always maps to close", () => {
  assert.equal(dialogKeyIntent({ ...baseKey, key: "Escape" }), "close");
  assert.equal(dialogKeyIntent({ ...baseKey, key: "Escape", targetTag: "input", atFirst: true }), "close");
});

test("REQ-V2-24 Enter 触发主按钮: only plain Enter outside a textarea with an enabled primary", () => {
  assert.equal(dialogKeyIntent({ ...baseKey, key: "Enter" }), "primary");
  assert.equal(dialogKeyIntent({ ...baseKey, key: "Enter", targetTag: "input" }), "primary");
  assert.equal(dialogKeyIntent({ ...baseKey, key: "Enter", targetTag: "textarea" }), "ignore");
  assert.equal(dialogKeyIntent({ ...baseKey, key: "Enter", metaKey: true }), "ignore");
  assert.equal(dialogKeyIntent({ ...baseKey, key: "Enter", ctrlKey: true }), "ignore");
  assert.equal(dialogKeyIntent({ ...baseKey, key: "Enter", hasPrimary: false }), "ignore");
});

test("REQ-V2-24 Tab 不出弹窗: Tab at last wraps to first, Shift+Tab at first wraps to last", () => {
  assert.equal(dialogKeyIntent({ ...baseKey, key: "Tab", atLast: true }), "trap-next");
  assert.equal(dialogKeyIntent({ ...baseKey, key: "Tab", atLast: false }), "ignore");
  assert.equal(
    dialogKeyIntent({ ...baseKey, key: "Tab", shiftKey: true, atFirst: true }),
    "trap-prev",
  );
  assert.equal(dialogKeyIntent({ ...baseKey, key: "Tab", shiftKey: true, atFirst: false }), "ignore");
  assert.equal(dialogKeyIntent({ ...baseKey, key: "Tab", shiftKey: true, atLast: true }), "ignore");
  assert.equal(dialogKeyIntent({ ...baseKey, key: "a" }), "ignore");
});

test("REQ-V2-24 关闭后焦点回触发元素: click trigger first, else active element outside body/dialog", () => {
  assert.equal(
    dialogReturnFocusChoice({
      hasActive: true,
      activeIsBody: false,
      activeInDialog: false,
      hasTrigger: true,
    }),
    "trigger",
  );
  assert.equal(
    dialogReturnFocusChoice({
      hasActive: true,
      activeIsBody: false,
      activeInDialog: false,
      hasTrigger: false,
    }),
    "active",
  );
  assert.equal(
    dialogReturnFocusChoice({
      hasActive: true,
      activeIsBody: true,
      activeInDialog: false,
      hasTrigger: true,
    }),
    "trigger",
  );
  assert.equal(
    dialogReturnFocusChoice({
      hasActive: true,
      activeIsBody: false,
      activeInDialog: true,
      hasTrigger: true,
    }),
    "trigger",
  );
  assert.equal(
    dialogReturnFocusChoice({
      hasActive: true,
      activeIsBody: true,
      activeInDialog: false,
      hasTrigger: false,
    }),
    "none",
  );
});
