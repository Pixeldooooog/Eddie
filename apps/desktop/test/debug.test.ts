import { expect, test } from "bun:test";
import session from "../../../contracts/tools/example.json" with { type: "json" };
import { debugPreview, report } from "../../../contracts/tools/index.js";
import { toggle } from "../src/debug/breakpoints.js";
import { parseConfig } from "../src/debug/config.js";

test("R9 debugger accepts launch-only config and user selected breakpoints", () => {
  const c = parseConfig({
    adapter: "lldb",
    program: "build/test",
    args: ["--name", "a b"],
    env: { LEVEL: "trace" },
  });
  expect(c.args).toEqual(["--name", "a b"]);
  expect(() => parseConfig({ ...c, preLaunchTask: "command" })).toThrow();
  expect(() => parseConfig({ ...c, request: "attach" })).toThrow();
  expect(() => parseConfig({ ...c, env: { "invalid key": "x" } })).toThrow();
  const a = toggle([], "测试.c", 2);
  const b = toggle(a, "测试.c", 2, "n > 1");
  expect(a[0]?.condition).toBeNull();
  expect(b[0]?.condition).toBe("n > 1");
  expect(toggle(b, "测试.c", 2)).toEqual([]);
  const view = {
    adapter: session.adapter,
    tool: "/tool",
    flags: [],
    program: "/fixture/a",
    cwd: "/fixture",
    args: c.args,
    environment: ["LEVEL"],
    breakpoints: b,
    stopOnEntry: false,
  };
  expect(debugPreview({ session, view })).toBe(true);
  expect(debugPreview({ session, view: { ...view, environment: c.env } })).toBe(false);
  expect(
    report({
      state: "unknown",
      stop: 1,
      thread: 1,
      reason: "",
      output: "",
      clipped: false,
      breakpoints: [],
    }),
  ).toBe(false);
});
