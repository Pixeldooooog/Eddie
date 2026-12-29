import { expect, test } from "bun:test";
import pkg from "../../package.json" with { type: "json" };
import template from "../../packages/eddie/package.json" with { type: "json" };
import tauri from "../../src-tauri/tauri.conf.json" with { type: "json" };
import policy from "./policy.json" with { type: "json" };

test("R25 one build version and no silent data migration", async () => {
  const cargo = await Bun.file(new URL("../../Cargo.toml", import.meta.url)).text();
  expect(cargo.match(/^version = "([^"]+)"/m)?.[1]).toBe(pkg.version);
  expect(template.version).toBe(pkg.version);
  expect(tauri.identifier).toBe(policy.identifier);
  expect(policy.automaticUpdates).toBeFalse();
  expect(Object.values(policy.data).every((v) => v === 1)).toBeTrue();
});
