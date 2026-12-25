import { createSignal, mapArray } from "solid-js";
import h from "solid-js/h";
import { render } from "solid-js/web";
import { type Frame, type Mount, start } from "./scene.js";

export const solidTree: Mount = (mount) => {
  const [current, set] = createSignal<Frame>(start);
  const dispose = render(() => {
    const leaves = mapArray(
      () => current().rows,
      (row) =>
        h(
          "div",
          {
            role: "treeitem",
            "aria-level": "2",
            "aria-selected": () => String(current().selected === row.id),
            style: { top: `${row.id * 20}px` },
          },
          row.name,
        )(),
    );
    return h(
      "div",
      { role: "tree" },
      h(
        "div",
        { role: "treeitem", "aria-expanded": () => String(current().expanded), "aria-level": "1" },
        "wide/",
      ),
      h("div", { class: "window" }, h("div", { class: "content" }, leaves)),
    )();
  }, mount);
  return {
    commit: (frame) => {
      set(frame);
    },
    dispose,
  };
};
