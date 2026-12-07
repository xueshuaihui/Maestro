/**
 * Registers the `@maestro/ui` resolve hook before the test runner loads anything.
 *
 * Used only by `pnpm run test:components`. The product build does not depend on
 * it: Vite applies the same mapping through `resolve.alias`.
 */

import { register } from "node:module";

register("./alias-hooks.mjs", import.meta.url);
