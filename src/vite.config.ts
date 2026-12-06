import { defineConfig } from "vite";

export default defineConfig({
  // Vite's esbuild handles React 17+ automatic JSX without the Babel-based
  // plugin, keeping the dependency graph inside the frozen license whitelist.
  esbuild: {
    jsx: "automatic",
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
