import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    include: ["__test__/**/*.test.ts"],
    globalSetup: ["__test__/helpers/build-cli.ts"],
  },
});
