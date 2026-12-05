import { execFileSync, spawn } from "node:child_process";
import { copyFileSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const scaffoldCommit = "e1d99b6";
const language = process.argv[2];
const settings = {
  go: { port: 8795, folder: "laravel-go-test" },
  rust: { port: 8796, folder: "laravel-rust-test" },
};
if (!(language in settings)) {
  throw new Error(`fresh.mjs takes go or rust, not ${language}`);
}
const { port, folder } = settings[language];
const root = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const workspace = join(tmpdir(), `pulsar-fresh-${language}`);
const app = join(workspace, folder);

function insert(path, anchor, addition) {
  const source = readFileSync(path, "utf8");
  if (!source.includes(anchor)) {
    throw new Error(`${path} no longer contains ${JSON.stringify(anchor)}; update the fresh install steps`);
  }
  writeFileSync(path, source.replace(anchor, anchor + addition));
}

function installGo() {
  writeFileSync(join(app, "go.mod"), readFileSync(join(app, "go.mod"), "utf8") + `\nrequire panel.local/panel v0.0.0\n\nreplace panel.local/panel => ${join(root, "pulsar-go")}\n`);
  insert(join(app, "bootstrap/app.go"), '\t"go.laravel.com/web"\n', '\n\t"panel.local/panel"\n');
  insert(join(app, "bootstrap/app.go"), "\t\tViews: resources.Views,\n", "\t\tPackages: []laravel.Package{panel.New()},\n");
}

function installRust() {
  insert(join(app, "Cargo.toml"), 'laravel-rust = { version = "0.2", features = ["database-sqlite", "redis", "sqs"] }\n', `panel = { path = "${join(root, "pulsar-rust")}" }\n`);
  insert(join(app, "src/app.rs"), "    Application::configure()\n", "        .with_providers(|providers| {\n            providers.add(panel::PanelServiceProvider::<User>::new().replacing_inertia::<HandleInertiaRequests>());\n        })\n");
  insert(join(app, "src/app.rs"), "            auth.session::<model::Users<User>>();\n", '            auth.discover("panel");\n');
}

rmSync(workspace, { recursive: true, force: true });
mkdirSync(workspace, { recursive: true });
const archive = execFileSync("git", ["archive", scaffoldCommit, folder], { cwd: root });
execFileSync("tar", ["-x", "-C", workspace], { input: archive });
copyFileSync(join(app, ".env.example"), join(app, ".env"));

const database = join(workspace, "database.sqlite");
const env = {
  ...process.env,
  DATABASE_URL: language === "go"
    ? `sqlite:${database}`
    : `sqlite://${database}?mode=rwc`,
  APP_URL: `http://127.0.0.1:${port}`,
  CARGO_TARGET_DIR: join(tmpdir(), "pulsar-fresh-rust-target"),
};
const binary = language === "go"
  ? join(workspace, "fresh-go")
  : join(env.CARGO_TARGET_DIR, "debug", "laravel-rust-test");

function run(command, args) {
  execFileSync(command, args, { cwd: app, env, stdio: ["ignore", "ignore", "inherit"] });
}

if (language === "go") {
  installGo();
  run("go", ["mod", "tidy"]);
  run("go", ["build", "-o", binary, "."]);
} else {
  installRust();
  run("cargo", ["build", "-q"]);
}
run(binary, ["key:generate"]);
run(binary, ["migrate", "--force"]);
run(binary, ["db:seed"]);

const server = spawn(binary, ["serve", "--host", "127.0.0.1", "--port", String(port)], { cwd: app, env, stdio: "inherit" });
for (const signal of ["SIGINT", "SIGTERM"]) {
  process.on(signal, () => server.kill(signal));
}
server.on("exit", (code) => process.exit(code ?? 0));
