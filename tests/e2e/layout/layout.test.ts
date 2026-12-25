import { expect, test } from "bun:test";
import {
  arrange,
  cycle,
  initial,
  type Region,
  resize,
  restore,
  toggle,
} from "../../../apps/desktop/src/shell/layout.js";

test("R26 F6 cycles visible regions, closing restores previous target", () => {
  let layout = initial();
  expect(cycle(layout, 1280, 1)).toBe("assistant");
  layout = toggle(layout, "bottom");
  expect(layout.focus).toBe("bottom");
  expect(cycle(layout, 1280, -1)).toBe("assistant");
  expect(toggle(layout, "bottom").focus).toBe("editor");
});
test("R26 narrow views retain access to explorer and assistants", () => {
  const start = initial();
  expect(arrange(start, 630).visible).toEqual(["editor"]);
  let next = start;
  for (const region of ["left", "assistant", "bottom"] as Region[]) {
    next = toggle(next, region, true);
    expect(arrange(next, 630).visible).toContain(region);
    expect(arrange(next, 630).visible).toContain("editor");
  }
  expect(arrange(next, 1280).visible).toHaveLength(4);
});
test("R26 persisted layout clamps sizes without persisting content or focus", () => {
  const l = resize(toggle(initial(), "bottom"), "left", 12000);
  expect(l.left).toBeLessThanOrEqual(560);
  expect(restore(JSON.stringify(l))).toEqual({ ...l, focus: "editor", back: "editor" });
  expect(restore('{"version":2,"left":0}')).toEqual(initial());
  expect(restore("bad")).toEqual(initial());
  expect(arrange(l, 1050).editor).toBeGreaterThanOrEqual(320);
});
