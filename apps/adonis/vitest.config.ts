import { defineConfig } from "vitest/config";

// Each test starts with the real globals and methods again.
export default defineConfig({ test: { restoreMocks: true, unstubGlobals: true } });
