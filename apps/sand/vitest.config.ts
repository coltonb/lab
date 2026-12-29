import { defineConfig } from "vitest/config";

export default defineConfig({
  resolve: {
    // wasm-bindgen writes ./sand.js at build time, and it needs a GPU.
    alias: [
      {
        find: /^\.\/sand\.js$/,
        replacement: new URL("test/fake-sand.ts", import.meta.url).pathname,
      },
    ],
  },
  test: { restoreMocks: true, unstubGlobals: true },
});
