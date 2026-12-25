import { expect, test } from "bun:test";
import panel from "../panels/example.json" with { type: "json" };
import debuggerId from "./example.json" with { type: "json" };
import { allowed, debugSession, gitStatus, oid, shell, stage } from "./index.js";

test("WS-7 terminal kinds, debugger state and session identity stay separate", () => {
  expect(debugSession(debuggerId)).toBeTrue();
  for (const patch of [{ serial: 0 }, { version: 2 }, { command: "run" }, { adapter: "sh" }])
    expect(debugSession({ ...debuggerId, ...patch })).toBeFalse();
  expect(shell(panel)).toBeFalse();
  expect(shell({ ...panel, provider: "shell" })).toBeTrue();
  expect(shell({ ...panel, provider: "shell", cwd: "../" })).toBeFalse();
  expect(allowed("pause", "stopped")).toBeFalse();
  expect(allowed("continue", "stopped")).toBeTrue();
  expect(allowed("next", "running")).toBeFalse();
  expect(allowed("out", "exited")).toBeFalse();
});
test("R8 no abbreviated object or incomplete stage in a write preview", () => {
  const ok = { head: "a".repeat(40), entries: [], skipped: 0, branch: "main" };
  expect(gitStatus(ok)).toBeTrue();
  expect(gitStatus({ ...ok, head: "abc123" })).toBeFalse();
  expect(oid("1".repeat(64))).toBeTrue();
  expect(stage({ id: "id", path: "p", hunks: [] })).toBeFalse();
});
