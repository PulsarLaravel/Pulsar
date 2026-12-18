import { existsSync, readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import Ajv2020 from "ajv/dist/2020.js";
import addFormats from "ajv-formats";

type Scenario = {
  name: string;
  schema?: string;
  partial?: string[];
  languages: string[];
};

type Capture = {
  status: number;
  location: string | null;
  component: string | null;
  props: Record<string, unknown> | null;
  live_props: Record<string, unknown> | null;
  deferred_props: Record<string, string[]> | null;
};

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "..");
const captures = resolve(here, "captures");
const scenarios: Scenario[] = JSON.parse(readFileSync(resolve(here, "scenarios.json"), "utf8"));

const ajv = new Ajv2020({ strict: false, allErrors: true });
addFormats(ajv);
const protocol = resolve(root, "docs", "protocol");
const schemaFiles = ["shared", "field", "login", "dashboard", "resource-index", "resource-detail", "resource-form", "lens", "tokens", "notifications"];
for (const name of schemaFiles) {
  ajv.addSchema(JSON.parse(readFileSync(resolve(protocol, `${name}.schema.json`), "utf8")));
}

const timestamp = /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}Z$/;

function normalizedTimestamps(value: unknown): unknown {
  if (Array.isArray(value)) {
    return value.map(normalizedTimestamps);
  }
  if (value && typeof value === "object") {
    return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, normalizedTimestamps(item)]));
  }
  if (typeof value === "string" && timestamp.test(value)) {
    return "1970-01-01T00:00:00Z";
  }

  return value;
}

type RpcAnswer = { result?: { serverInfo?: Record<string, unknown>; content?: { type: string; text: string }[] } };

function comparableRpc(rpc: unknown): unknown {
  const answer = rpc as RpcAnswer | undefined;
  if (!answer?.result) {
    return rpc;
  }
  const result: Record<string, unknown> = { ...answer.result };
  if (answer.result.serverInfo) {
    const { name: _name, ...serverInfo } = answer.result.serverInfo;
    result.serverInfo = serverInfo;
  }
  if (answer.result.content) {
    result.content = answer.result.content.map((item) => ({ ...item, text: normalizedTimestamps(JSON.parse(item.text)) }));
  }

  return { ...answer, result };
}

function comparable(captured: Capture): Capture {
  if (!captured.props) {
    return captured;
  }
  const props: Record<string, unknown> = { ...captured.props };
  const panel = props.panel as Record<string, unknown> | undefined;
  if (panel) {
    const { name: _name, ...rest } = panel;
    props.panel = rest;
  }
  if (typeof props.mcp_url === "string") {
    props.mcp_url = new URL(props.mcp_url).pathname;
  }
  if (props.rpc) {
    props.rpc = comparableRpc(props.rpc);
  }
  if (typeof props.csv === "string") {
    props.csv = props.csv.replace(/\b\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}Z\b/g, "1970-01-01T00:00:00Z");
  }

  return { ...captured, props };
}

function capture(language: string, name: string): Capture {
  const file = resolve(captures, language, `${name}.json`);
  if (!existsSync(file)) {
    throw new Error(`no ${language} capture for ${name} at ${file}`);
  }

  return JSON.parse(readFileSync(file, "utf8"));
}

describe("conformance captures", () => {
  for (const scenario of scenarios) {
    for (const language of scenario.languages) {
      it(`${language} captured ${scenario.name}`, () => {
        expect(capture(language, scenario.name)).toBeTruthy();
      });

      if (scenario.partial) {
        it(`${language} ${scenario.name} loads ${scenario.partial.join(", ")}`, () => {
          const props = capture(language, scenario.name).props ?? {};
          for (const path of scenario.partial!) {
            const loaded = path.split(".").reduce<unknown>((value, key) => (value as Record<string, unknown> | undefined)?.[key], props);
            expect(loaded, path).toBeTruthy();
          }
        });
      }

      if (scenario.schema) {
        it(`${language} ${scenario.name} matches the ${scenario.schema} schema`, () => {
          const captured = capture(language, scenario.name).props as Record<string, unknown> | undefined;
          const props = captured && "json" in captured ? captured.json : captured;
          const validate = ajv.getSchema(`https://panel.local/protocol/v0/${scenario.schema}.schema.json`);
          expect(validate).toBeTruthy();
          expect(validate!(props), JSON.stringify(validate!.errors)).toBe(true);
        });
      }
    }

    if (scenario.languages.length > 1) {
      it(`${scenario.name} is identical in go and rust`, () => {
        const [first, ...rest] = scenario.languages;
        for (const language of rest) {
          expect(comparable(capture(language, scenario.name))).toEqual(comparable(capture(first, scenario.name)));
        }
      });
    }
  }
});

describe("csv exports", () => {
  const csvScenarios = scenarios.filter((scenario) => scenario.name.startsWith("vehicles-export-csv"));
  const csvOf = (language: string, name: string) => capture(language, name).props?.csv;

  it("has the default and the sorted export", () => {
    expect(csvScenarios.map((scenario) => scenario.name)).toEqual(
      expect.arrayContaining(["vehicles-export-csv", "vehicles-export-csv-sort-mileage-asc"]),
    );
  });

  for (const scenario of csvScenarios) {
    for (const language of scenario.languages) {
      it(`${language} ${scenario.name} is a real csv`, () => {
        const captured = capture(language, scenario.name);
        const csv = captured.props?.csv;

        expect(captured.status).toBe(200);
        expect(typeof csv).toBe("string");
        expect((csv as string).startsWith("\uFEFFid,")).toBe(true);
        expect((csv as string).trim().split("\n").length).toBeGreaterThan(1);
      });
    }
  }

  for (const language of ["go", "rust"]) {
    it(`${language} sorted csv differs from the default one`, () => {
      expect(csvOf(language, "vehicles-export-csv-sort-mileage-asc")).not.toBe(csvOf(language, "vehicles-export-csv"));
    });
  }
});
