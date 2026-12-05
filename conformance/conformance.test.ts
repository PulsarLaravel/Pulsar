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
};

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "..");
const captures = resolve(here, "captures");
const scenarios: Scenario[] = JSON.parse(readFileSync(resolve(here, "scenarios.json"), "utf8"));

const ajv = new Ajv2020({ strict: false, allErrors: true });
addFormats(ajv);
const protocol = resolve(root, "docs", "protocol");
const schemaFiles = ["shared", "field", "login", "dashboard", "resource-index", "resource-detail", "resource-form", "lens"];
for (const name of schemaFiles) {
  ajv.addSchema(JSON.parse(readFileSync(resolve(protocol, `${name}.schema.json`), "utf8")));
}

function comparable(captured: Capture): Capture {
  const panel = captured.props?.panel as Record<string, unknown> | undefined;
  if (!panel) {
    return captured;
  }
  const { name: _name, ...rest } = panel;

  return { ...captured, props: { ...captured.props, panel: rest } };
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
          const props = capture(language, scenario.name).props;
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
