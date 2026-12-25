import { expect, test } from "bun:test";
import { keyName } from "../../../apps/desktop/src/shell/shortcuts.js";
import { keyboard } from "../../../apps/desktop/src/terminal/index.js";

test("AW-6 keyboard routes and only explicit return", () => {
  for (const [letter, shiftKey, altKey, command] of [
    ["L", false, false, "⌘L"],
    ["L", true, false, "⇧⌘L"],
    ["L", false, true, "⌥⌘L"],
    ["O", false, true, "⌥⌘O"],
  ] as const) {
    expect(
      keyName({
        key: letter,
        code: `Key${letter}`,
        shiftKey,
        altKey,
        metaKey: true,
        ctrlKey: false,
      }),
    ).toBe(command);
  }
  expect(() => keyboard("\r", false)).toThrow();
  expect(() => keyboard("abc\n", true)).toThrow();
  expect(keyboard("你好", false)).toEqual({ type: "key", data: "你好" });
  expect(keyboard("\r", true)).toEqual({ type: "return" });
});
