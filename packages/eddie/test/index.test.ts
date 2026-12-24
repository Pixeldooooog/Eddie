import { expect, test } from "bun:test";
import app from "../../../package.json" with { type: "json" };
import pkg from "../package.json" with { type: "json" };
import { version } from "../src/index.js";

test("keeps the application, browser and native workspace versions aligned", async () => {
  const cargo = await Bun.file(new URL("../../../Cargo.toml", import.meta.url)).text();
  expect(version()).toBe(pkg.version);
  expect(version()).toBe(app.version);
  expect(Bun.TOML.parse(cargo)).toMatchObject({ workspace: { package: { version: version() } } });
});
