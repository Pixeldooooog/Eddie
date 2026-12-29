import { expect, test } from "bun:test";
import { prepare } from "../../apps/desktop/src/context/rules.js";
import sample from "../../contracts/diagnostics/example.json" with { type: "json" };
import { report } from "../../contracts/diagnostics/index.js";
import fixture from "../../contracts/panels/example.json" with { type: "json" };
import { panel } from "../../contracts/panels/index.js";

test("R28 reject appended strings in reports and flag clipboard before PTY delivery", () => {
  if (!panel(fixture)) throw Error();
  const canary = "API_KEY=EDDIE_FAKE_1001";
  expect(report(sample)).toBeTrue();
  for (const key of [
    "argv",
    "paths",
    "log",
    "secret",
    "processes",
    "hostPhysical",
    "trace",
    "cache",
  ])
    expect(report({ ...sample, [key]: canary })).toBeFalse();
  const plan = prepare(
    { source: "clipboard", text: canary, references: [] },
    fixture,
    fixture,
    true,
  );
  expect(plan.sensitive).toBeTrue();
  expect(plan.request.sensitive).toBeFalse();
  expect(plan.request).not.toHaveProperty("submit");
});
