/**
 * Adapter registration for this Harness build.
 *
 * The Harness Foundation owns exactly one *code* adapter: TASK-I0.1-001.
 * Tasks 002..007 are discovered from their own write scope at runtime
 * (`<spike-root>/<TASK-ID>/adapter.json`, see src/lib/discovery.ts) and need no
 * change to this file, which is what DOC-044 §9 requires. Until a task ships a
 * valid descriptor its scenarios resolve to ADAPTER_UNAVAILABLE, which is the
 * proof that the Harness does not fake results.
 */

import { registerAdapter, registeredTaskIds } from "./adapters";
import { createTask001Adapter } from "./task001Adapter";

/** Registers only the built-in adapter; discovered ones are added on top. */
export function registerBuiltinAdapters(): string[] {
  registerAdapter(createTask001Adapter());
  return registeredTaskIds();
}
