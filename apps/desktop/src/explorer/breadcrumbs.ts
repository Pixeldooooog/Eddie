import { element, node } from "../dom.js";
import { control } from "../shell/controls.js";
import { icon } from "../shell/icons.js";
import type { Target } from "./branches.js";
export function breadcrumbs(target: Target | undefined, reveal: (target: Target) => unknown) {
  const bar = element("breadcrumbs");
  bar.replaceChildren();
  if (!target) return;
  const { root, path } = target;
  const parts = root.singleFile ? [] : path.split("/").filter(Boolean);
  bar.append(
    control(
      root.name,
      () => reveal({ root, path: root.singleFile ? root.name : "" }),
      root.singleFile ? "file" : "folder",
    ),
  );
  parts.forEach((part, i) => {
    const destination = { root, path: parts.slice(0, i + 1).join("/") };
    bar.append(
      icon("chevron", 11),
      control(part, () => reveal(destination)),
    );
  });
  bar.append(node("span", "push"));
  bar.scrollLeft = bar.scrollWidth;
}
