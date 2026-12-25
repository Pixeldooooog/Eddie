import { expect, test } from "bun:test";
import { prepare } from "../../../apps/desktop/src/context/rules.js";
import example from "../../../contracts/panels/example.json" with { type: "json" };
import type { Panel } from "../../../contracts/panels/index.js";

test("R9 clipboard multiline confirmation cannot be reused as return or as a tool source", () => {
  const panel: Panel = { ...(example as Panel), provider: "shell" };
  const body = { source: "clipboard" as const, text: "pwd\r\necho test", references: [] };
  const plan = prepare(body, panel, panel, true);
  expect(plan.multiline).toBe(true);
  expect(plan.request.multiline).toBe(false);
  expect(plan.request.text).toBe("pwd\necho test");
  expect(prepare({ ...body, text: "pw\td" }, panel, panel, true).multiline).toBe(true);
  expect(prepare({ ...body, text: "pwd" }, panel, panel, true).multiline).toBe(false);
  expect(() => prepare(body, panel, panel, false)).toThrow();
  expect(() => prepare({ ...body, source: "terminal" }, panel, panel, true)).toThrow();
});
