import { createElement as h, memo } from "react";
import { flushSync } from "react-dom";
import { createRoot } from "react-dom/client";
import { type Frame, type Mount, type Row, start } from "./scene.js";

const Leaf = memo(({ row, active }: { row: Row; active: boolean }) =>
  h(
    "div",
    { role: "treeitem", "aria-selected": active, "aria-level": 2, style: { top: row.id * 20 } },
    row.name,
  ),
);
function Tree({ frame }: { frame: Frame }) {
  return h(
    "div",
    { role: "tree" },
    h("div", { role: "treeitem", "aria-expanded": frame.expanded, "aria-level": 1 }, "wide/"),
    h(
      "div",
      { className: "window" },
      h(
        "div",
        { className: "content" },
        frame.rows.map((row) => h(Leaf, { key: row.id, row, active: frame.selected === row.id })),
      ),
    ),
  );
}
export const reactTree: Mount = (mount) => {
  const root = createRoot(mount);
  const commit = (frame: Frame) => flushSync(() => root.render(h(Tree, { frame })));
  commit(start);
  return { commit, dispose: () => root.unmount() };
};
