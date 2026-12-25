import { expect, test } from "bun:test";
import shared from "./example.json" with { type: "json" };
import { anchor, lease, packs } from "./index.js";

test("LS-1 and LS-4 reject unknown capabilities, stale format, inverted ranges and bad encodings", () => {
  expect(lease(shared)).toBe(true);
  expect(packs.find((p) => p.id === "go")?.server).toBe("gopls");
  for (const patch of [
    { generation: 0 },
    { capabilities: ["executeCommand"] },
    { encoding: "bytes" },
    { version: 2 },
  ])
    expect(lease({ ...shared, ...patch })).toBe(false);
  expect(
    anchor({ path: "a", label: "x", start: { line: 1, utf16: 1 }, end: { line: 1, utf16: 0 } }),
  ).toBe(false);
});
