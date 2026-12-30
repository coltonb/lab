import { defineConfig } from "drizzle-kit";

// After changing the schema: pnpm exec drizzle-kit generate, in apps/adonis.
export default defineConfig({
  dialect: "sqlite",
  schema: "./src/db/schema.ts",
  out: "./drizzle",
});
