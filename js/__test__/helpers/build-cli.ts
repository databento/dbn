import { execFileSync } from "node:child_process";

import { WORKSPACE_DIR } from "./fixtures.js";

/** Builds the `dbn` CLI that the fixture tests compare against. */
export default function setup(): void {
  execFileSync("cargo", ["build", "--quiet", "--package", "dbn-cli"], {
    cwd: WORKSPACE_DIR,
    stdio: ["ignore", "ignore", "inherit"],
  });
}
