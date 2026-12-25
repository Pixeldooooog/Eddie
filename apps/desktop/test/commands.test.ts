import { expect, test } from "bun:test";
import { filter, fromAction } from "../src/commands/palette.js";
import { commands, page, preview } from "../src/settings/protocol.js";

test("OT-1 menus and keyboard share a registered offline action", () => {
  const actions: string[] = [];
  const entry = {
    id: "workspace.open",
    title: "打开项目",
    group: "文件",
    key: "⌘O",
    keywords: "folder",
  };
  const items = [fromAction(entry, (id) => actions.push(id))];
  expect(commands([entry])).toBe(true);
  filter(items, "文件 folder")[0]?.choose();
  filter(items, "⌘o")[0]?.choose();
  expect(actions).toEqual(["workspace.open", "workspace.open"]);
  expect(filter(items, "not registered")).toEqual([]);
});
test("OT-2 stale and malformed settings contracts cannot mount", () => {
  expect(page({ version: 2, items: [], commands: [] })).toBe(false);
  expect(preview({ version: 1, scope: "argument", key: "editor.tabSize", token: "a" })).toBe(false);
});
