import assert from "node:assert/strict";
import { chmodSync, existsSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import expected from "./expected.json" with { type: "json" };
import { generate, type Scenario, scenarios, seed, version } from "./generate.js";
import { inspect } from "./inspect.js";

function selection(arg: string | undefined): readonly Scenario[] {
  if (arg === undefined) return scenarios;
  const sample = scenarios.find((name) => name === arg);
  if (!sample) throw new Error("Expected S0 through S7");
  return sample === "S5" ? ["S2", "S5"] : [sample];
}

function build(samples: readonly Scenario[], keep: boolean) {
  const dir = mkdtempSync(join(tmpdir(), "eddie-fixtures-"));
  const results: Partial<Record<Scenario, ReturnType<typeof inspect>>> = {};
  let completed = false;
  try {
    for (const id of samples) {
      generate(dir, id);
      const actual = inspect(dir, id);
      results[id] = actual;
      console.log(id, actual.files, "files,", actual.bytes, "bytes,", actual.sha256);
    }
    writeFileSync(
      join(dir, "manifest.json"),
      `${JSON.stringify({ version, seed, scenarios: results }, null, 2)}\n`,
    );
    if (keep) console.log(dir);
    completed = true;
  } finally {
    if (!keep || !completed) {
      const restricted = join(dir, "S7/shop/restricted");
      if (existsSync(restricted)) chmodSync(restricted, 0o700);
      rmSync(dir, { recursive: true });
    }
  }
}

const [action, sample, ...extra] = process.argv.slice(2);
if ((action !== "generate" && action !== "check") || extra.length) {
  throw new Error("Usage: bun benchmarks/fixtures/run.ts generate|check [S0…S7]");
}
assert.equal(version, expected.version);
assert.equal(seed, expected.seed);
build(selection(sample), action === "generate");
