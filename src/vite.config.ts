import { fileURLToPath, URL } from "node:url";

import { defineConfig } from "vite";

/**
 * `@maestro/ui` is a module name over the single-package workspace, not a second
 * package (PCR-I1.1-014-003). These aliases must stay in sync with the `paths`
 * blocks in tsconfig.web.json and tsconfig.ui.json; a drift shows up immediately
 * as a typecheck or bundle failure.
 */
const maestroUi = {
  "@maestro/ui/antd": fileURLToPath(new URL("./src/shared/ui/antd/index.ts", import.meta.url)),
  "@maestro/ui/maestro": fileURLToPath(new URL("./src/shared/ui/maestro/index.ts", import.meta.url)),
  "@maestro/ui": fileURLToPath(new URL("./src/shared/ui/index.ts", import.meta.url)),
};

export default defineConfig({
  // Vite's esbuild handles React 17+ automatic JSX without the Babel-based
  // plugin, keeping the dependency graph inside the frozen license whitelist.
  esbuild: {
    jsx: "automatic",
  },
  resolve: {
    // Order matters: the more specific specifiers must win over the bare one.
    alias: maestroUi,
  },
  build: {
    outDir: "dist/web",
    emptyOutDir: true,
  },
  server: {
    host: "127.0.0.1",
    port: 5173,
    strictPort: true,
  },
});
