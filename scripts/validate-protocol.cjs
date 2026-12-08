const path = require("path");
const fs = require("fs");
const root = path.resolve(process.argv[2]);
const schemaName = process.argv[3];
const ui = path.join(root, "pulsar-ui", "node_modules");
const Ajv2020 = require(path.join(ui, "ajv", "dist", "2020"));
const addFormats = require(path.join(ui, "ajv-formats"));
const protocol = path.join(root, "docs", "protocol");
const ajv = new Ajv2020({ strict: false, allErrors: true });
addFormats(ajv);
for (const file of fs.readdirSync(protocol).filter((name) => name.endsWith(".schema.json"))) {
  ajv.addSchema(JSON.parse(fs.readFileSync(path.join(protocol, file), "utf8")));
}
// A schema name, or a name and a $def within it: "lens" or "field#/$defs/relationIndex".
const [schemaFile, pointer] = schemaName.split("#");
const schemaId = `https://panel.local/protocol/v0/${schemaFile}.schema.json${pointer ? `#${pointer}` : ""}`;
const validate = ajv.getSchema(schemaId);
if (!validate) {
  process.stderr.write(`no schema ${schemaId}\n`);
  process.exit(2);
}
const data = JSON.parse(fs.readFileSync(0, "utf8"));
const ok = validate(data);
process.stdout.write(JSON.stringify({ ok, errors: validate.errors || [] }));
