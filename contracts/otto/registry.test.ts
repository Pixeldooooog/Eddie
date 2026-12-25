import { expect, test } from "bun:test";
import sample from "./example.json" with { type: "json" };
import { registry, response, suggestion } from "./index.js";

test("OT-1 only known low-risk suggestions cross the model boundary", () => {
  expect(response(sample)).toBe(true);
  expect(new Set(registry.map((t) => t.id)).size).toBe(registry.length);
  for (const t of registry.filter((t) => t.visibility === "user")) {
    expect(suggestion({ id: t.id, token: "synthetic" })).toBe(false);
  }
  expect(suggestion({ id: "settings.open", key: "editor.wrap", page: "fake" })).toBe(false);
});
