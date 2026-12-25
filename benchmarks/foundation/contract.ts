import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

function record(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === "object" && !Array.isArray(value);
}
type Field = { type: string; valid: (value: unknown) => boolean };

function field(spec: unknown): Field {
  assert(record(spec));
  if (spec.type === "string" && Array.isArray(spec.enum)) {
    const values = spec.enum;
    assert(values.length === 1 && typeof values[0] === "string");
    return { type: JSON.stringify(values[0]), valid: (value) => value === values[0] };
  }
  if (spec.type === "string")
    return { type: "string", valid: (value) => typeof value === "string" };
  if (spec.type === "integer" && spec.format === "uint32") {
    const { minimum, maximum } = spec;
    assert(minimum === 0 && maximum === 4294967295);
    return {
      type: "number",
      valid: (value) =>
        typeof value === "number" &&
        Number.isInteger(value) &&
        value >= minimum &&
        value <= maximum,
    };
  }
  if (JSON.stringify(spec.type) === '["string","null"]') {
    return { type: "string | null", valid: (value) => value === null || typeof value === "string" };
  }
  throw new Error("Unknown schema shape");
}

// T112 deliberately covers only this flat fixture. No application contract is generated.
function compile(schema: unknown) {
  assert(record(schema) && schema.type === "object" && schema.additionalProperties === false);
  assert(record(schema.properties) && Array.isArray(schema.required));
  const required = new Set<unknown>(schema.required);
  const fields = new Map(
    Object.entries(schema.properties).map(([key, spec]) => [key, field(spec)]),
  );
  const lines = Array.from(
    fields,
    ([key, f]) => `${JSON.stringify(key) + (required.has(key) ? "" : "?")}: ${f.type}`,
  );
  const valid = (value: unknown) => {
    if (!record(value) || Object.keys(value).some((key) => !fields.has(key))) return false;
    for (const [key, f] of fields) {
      if (!Object.hasOwn(value, key) ? required.has(key) : !f.valid(value[key])) return false;
    }
    return true;
  };
  return { type: `type Snapshot = {${lines.join("; ")}};`, valid };
}

function typecheck(type: string, ok: string) {
  const dir = mkdtempSync(join(tmpdir(), "eddie-contract-"));
  try {
    const source = join(dir, "consumer.ts");
    writeFileSync(
      source,
      [
        type,
        `const sample: Snapshot = ${ok};`,
        "// @ts-expect-error invalid version",
        'const bad: Snapshot = {...sample,version:"v2"};',
        "// @ts-expect-error missing text",
        'const missing: Snapshot = {version:"v1",documentId:"a",documentVersion:1};',
        "// @ts-expect-error extra payload",
        "const extra: Snapshot = {...sample,extra:1};",
      ].join("\n"),
    );
    const tsc = resolve(import.meta.dirname, "../../node_modules/typescript/bin/tsc");
    const check = Bun.spawnSync(
      [
        process.execPath,
        tsc,
        "--strict",
        "--exactOptionalPropertyTypes",
        "--skipLibCheck",
        "--noEmit",
        "--target",
        "ES2023",
        source,
      ],
      { cwd: dir },
    );
    assert.equal(check.exitCode, 0, check.stdout.toString() + check.stderr.toString());
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

const base = {
  version: "v1",
  documentId: "资料/带 空格.ts",
  documentVersion: 7,
  text: "订单🍎e\u0301\r\n",
};
const good = [
  base,
  { ...base, diskRevision: null },
  { ...base, diskRevision: "r1", documentVersion: 0xffffffff },
];
const bad = [
  null,
  [],
  { ...base, version: "v2" },
  { ...base, extra: "field" },
  { ...base, text: undefined },
  { ...base, diskRevision: 12 },
  ...[0x100000000, -1, 1.25, "7"].map((documentVersion) => ({ ...base, documentVersion })),
];
const vectors = [...good, ...bad].map((value) => JSON.stringify(value));
const probe = Bun.spawnSync(["cargo", "run", "--quiet", "--locked"], {
  cwd: import.meta.dirname,
  stdin: Buffer.from(`${vectors.join("\n")}\n`),
  timeout: 120000,
});
assert.equal(probe.exitCode, 0, probe.stderr.toString());
const lines = probe.stdout.toString().trim().split("\n");
assert.equal(lines.length, vectors.length + 1);
const schema = compile(JSON.parse(lines.shift() ?? "null"));
typecheck(schema.type, JSON.stringify(base));
for (const [i, vector] of vectors.entries()) {
  const value: unknown = JSON.parse(vector);
  const received: unknown = JSON.parse(lines[i] ?? "");
  assert.equal(schema.valid(value), i < good.length);
  assert.equal(received !== null, i < good.length);
  if (i < good.length) {
    assert(schema.valid(received));
    assert.deepEqual(received, { diskRevision: null, ...good[i] });
  }
}
assert.throws(() => field({ type: "array" }));
console.log(
  "T112 / R27",
  good.length,
  "round trips,",
  bad.length,
  "shared rejections. Generated consumer type checked.",
);
