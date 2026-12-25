import { expect, test } from "bun:test";
import { frames, visible } from "./src/scene.js";

test("T111 / WS-2 windows one S3 wide directory and preserves selection on reopen", () => {
  const end = visible({ first: 9999, selected: 9999, expanded: true });
  expect(end.rows.at(-1)?.name).toBe("order-09999.ts");
  expect(end.rows).toHaveLength(32);
  expect(end.first).toBe(9968);
  expect(visible({ first: 0, selected: 0, expanded: false }).rows).toHaveLength(0);
  expect(frames.at(-1)?.selected).toBe(9999);
  expect(frames.every((f) => f.rows.length <= 32)).toBe(true);
  expect(frames.filter((f) => f.expanded).length).toBeGreaterThan(100);
});
