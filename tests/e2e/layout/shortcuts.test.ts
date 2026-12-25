import { expect, test } from "bun:test";
import { keyName, Shortcuts } from "../../../apps/desktop/src/shell/shortcuts.js";

test("R26 conflicting bindings are disabled with both commands still available", () => {
  const keys = new Shortcuts();
  const key = keyName({
    key: "∫",
    code: "KeyB",
    altKey: true,
    ctrlKey: false,
    metaKey: true,
    shiftKey: false,
  });
  expect(key).toBe("⌥⌘B");
  const action = { id: "left", title: "a", key, run: () => 0 };
  expect(keys.register(action)).toBe(true);
  expect(keys.resolve(key)?.id).toBe("left");
  expect(keys.register({ ...action, id: "right" })).toBe(false);
  expect(keys.resolve(key)).toBeUndefined();
  expect(keys.all.size).toBe(2);
});
