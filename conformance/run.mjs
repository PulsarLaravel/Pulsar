import { spawnSync } from "node:child_process";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "..");
const env = { ...process.env, PANEL_CAPTURE_DIR: resolve(here, "captures") };

const steps = [
  {
    cwd: resolve(root, "pulsar-go-demo"),
    command: "go",
    args: ["test", "./tests/feature", "-run", "TestConformance", "-count=1"],
  },
  {
    cwd: resolve(root, "pulsar-rust-demo"),
    command: "cargo",
    args: ["test", "--test", "conformance"],
  },
  {
    cwd: here,
    command: "npx",
    args: ["vitest", "run"],
  },
];

for (const step of steps) {
  const result = spawnSync(step.command, step.args, { cwd: step.cwd, env, stdio: "inherit" });
  if (result.status !== 0) {
    process.exit(result.status ?? 1);
  }
}
