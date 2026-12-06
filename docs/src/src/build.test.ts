import test from "node:test";
import assert from "node:assert/strict";

import { BuildInfoError, describeBuild, isChannel, makeBuildInfo } from "./build.js";

test("accepts a valid descriptor", () => {
  const info = makeBuildInfo("maestro-desktop", "0.1.0", "dev");
  assert.equal(describeBuild(info), "maestro-desktop 0.1.0 (dev)");
});

test("rejects a blank name", () => {
  assert.throws(() => makeBuildInfo("  ", "0.1.0", "dev"), BuildInfoError);
});

test("rejects a non semver version", () => {
  assert.throws(() => makeBuildInfo("maestro-desktop", "0.1", "dev"), /MAJOR\.MINOR\.PATCH/);
});

test("rejects an unknown channel", () => {
  assert.throws(() => makeBuildInfo("maestro-desktop", "0.1.0", "nightly"), /unknown release channel/);
});

test("narrows channel values", () => {
  assert.equal(isChannel("stable"), true);
  assert.equal(isChannel("nightly"), false);
});
