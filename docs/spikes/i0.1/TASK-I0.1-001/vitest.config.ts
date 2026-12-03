import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    include: ["tests/**/*.test.ts"],
    // The integration tests launch a real child process and a real desktop window.
    testTimeout: 120_000,
    hookTimeout: 60_000,
    reporters: ["default"],
  },
});
