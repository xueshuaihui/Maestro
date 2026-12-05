/**
 * Adapter registration for this Harness build.
 *
 * ONLY TASK-I0.1-001 is registered. Tasks 002..007 register their own adapters
 * from their own write scope (DOC-044 §9) by calling `registerAdapter`; until
 * then their scenarios resolve to ADAPTER_UNAVAILABLE, which is the proof that
 * the Harness does not fake results.
 */

import { registerAdapter, registeredTaskIds, resetAdapterRegistry } from "./adapters";
import { createTask001Adapter } from "./task001Adapter";

export function registerDefaultAdapters(): string[] {
  resetAdapterRegistry();
  registerAdapter(createTask001Adapter());
  return registeredTaskIds();
}
