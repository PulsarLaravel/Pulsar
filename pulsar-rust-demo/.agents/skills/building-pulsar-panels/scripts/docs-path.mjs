#!/usr/bin/env node
import { execFileSync } from "node:child_process";
import { dirname, join } from "node:path";

const metadata = JSON.parse(
    execFileSync("cargo", ["metadata", "--format-version", "1"], {
        encoding: "utf8",
        maxBuffer: 256 * 1024 * 1024,
        stdio: ["ignore", "pipe", "inherit"],
    }),
);
const panel = metadata.packages.find((pkg) => pkg.name === "panel");

if (!panel) {
    console.error("panel package not found in cargo metadata");
    process.exit(1);
}

console.log(join(dirname(panel.manifest_path), "docs"));
