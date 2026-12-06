import { execFileSync, spawn } from "node:child_process";
import { rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const language = process.argv[2];
const ports = { go: 8791, rust: 8792 };
if (!(language in ports)) {
  throw new Error(`serve.mjs takes go or rust, not ${language}`);
}
const port = ports[language];
const root = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const scratch = join(tmpdir(), `pulsar-e2e-${language}.sqlite`);
for (const suffix of ["", "-shm", "-wal"]) {
  rmSync(scratch + suffix, { force: true });
}
const databaseUrl = language === "go"
  ? `sqlite:${scratch}`
  : `sqlite://${scratch}?mode=rwc`;
const env = {
  ...process.env,
  DATABASE_URL: databaseUrl,
  APP_URL: `http://127.0.0.1:${port}`,
  ADMIN_AI_PROVIDER: "anthropic",
  ANTHROPIC_API_KEY: "sk-e2e",
  ANTHROPIC_BASE_URL: `http://127.0.0.1:${process.env.STUB_MODEL_PORT ?? 8790}`,
};

const demo = language === "go"
  ? { cwd: join(root, "pulsar-go-demo"), build: ["go", ["build", "-o", join(tmpdir(), "pulsar-e2e-go"), "."]], binary: join(tmpdir(), "pulsar-e2e-go") }
  : { cwd: join(root, "pulsar-rust-demo"), build: ["cargo", ["build", "-q"]], binary: join(root, "pulsar-rust-demo/target/debug/pulsar-rust-demo") };

function run(command, args) {
  execFileSync(command, args, { cwd: demo.cwd, env, stdio: ["ignore", "ignore", "inherit"] });
}

function migrationTarget() {
  return execFileSync(demo.binary, ["migrate:status"], { cwd: demo.cwd, env, encoding: "utf8" });
}

run(...demo.build);
if (!migrationTarget().includes("pending")) {
  throw new Error(`the scratch database ${scratch} isn't empty; refusing to migrate a database that may be the dev one`);
}
run(demo.binary, ["migrate:fresh", "--force"]);
run(demo.binary, ["db:seed", "fleet"]);

const server = spawn(demo.binary, ["serve", "--host", "127.0.0.1", "--port", String(port)], { cwd: demo.cwd, env, stdio: "inherit" });
for (const signal of ["SIGINT", "SIGTERM"]) {
  process.on(signal, () => server.kill(signal));
}
server.on("exit", (code) => process.exit(code ?? 0));
