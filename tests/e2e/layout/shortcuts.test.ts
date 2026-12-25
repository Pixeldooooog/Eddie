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

test("R7 F2 renames a tree item or a symbol only in its own region", () => {
  const keys = new Shortcuts();
  const base = { key: "F2", run: () => 0, title: "重命名" };
  expect(keys.register({ ...base, id: "file.rename", scope: "left" })).toBeTrue();
  expect(keys.register({ ...base, id: "language.rename", scope: "editor" })).toBeTrue();
  expect(keys.resolve("F2", "left")?.id).toBe("file.rename");
  expect(keys.resolve("F2", "editor")?.id).toBe("language.rename");
  expect(keys.resolve("F2", "bottom")).toBeUndefined();
  expect(keys.resolve("F2", "assistant")).toBeUndefined();
  expect(keys.register({ ...base, id: "unscoped" })).toBeFalse();
  expect(keys.resolve("F2", "editor")).toBeUndefined();
});
