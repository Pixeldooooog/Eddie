import { afterEach, expect, test } from "bun:test";
import {
  chmodSync,
  existsSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  symlinkSync,
  unlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { generate } from "./generate.js";
import { inspect } from "./inspect.js";

const dirs: string[] = [];
function sample() {
  const base = mkdtempSync(join(tmpdir(), "eddie-test-"));
  dirs.push(base);
  return base;
}
afterEach(() => {
  for (const base of dirs.splice(0)) {
    const restricted = join(base, "S7/shop/restricted");
    if (existsSync(restricted)) chmodSync(restricted, 0o700);
    rmSync(base, { force: true, recursive: true });
  }
});

test("T103 / R1 rejects reuse and detects a missing first-screen marker", () => {
  const root = sample();
  generate(root, "S1");
  const file = join(root, "S1/main.go");
  const initial = readFileSync(file);
  expect(inspect(root, "S1")).toMatchObject({ files: 1, bytes: 1 << 20, depth: 0 });
  expect(() => generate(root, "S1")).toThrow();
  expect(readFileSync(file).equals(initial)).toBe(true);
  writeFileSync(file, initial.toString().replace("EDDIE_FIRST_SCREEN", "xxxxx_FIRST_SCREEN"));
  expect(() => inspect(root, "S1")).toThrow();
  initial[2048] = 88;
  writeFileSync(file, initial);
  expect(() => inspect(root, "S1")).toThrow("expected.json");
});

test("T103 / R18 compares real Git state, four link targets and independent roots", () => {
  const root = sample();
  const other = sample();
  for (const base of [root, other]) generate(base, "S7");
  const original = inspect(root, "S7");
  expect(original.links).toBe(4);
  expect(inspect(other, "S7")).toEqual(original);
  const link = join(root, "S7/shop/links/handler.go");
  unlinkSync(link);
  symlinkSync("../api/orders/service.go", link);
  expect(() => inspect(root, "S7")).toThrow();
  const service = join(other, "S7/shop/api/orders/service.go");
  writeFileSync(service, "unexpected\n");
  expect(() => inspect(other, "S7")).toThrow();
});

test("T103 / R23 checks empty and composite scenarios without starting any service", () => {
  const root = sample();
  generate(root, "S0");
  generate(root, "S5");
  expect(inspect(root, "S0")).toMatchObject({ files: 0, bytes: 0 });
  expect(inspect(root, "S5").files).toBe(1);
  writeFileSync(join(root, "S0/unexpected"), "");
  expect(() => inspect(root, "S0")).toThrow();
});
