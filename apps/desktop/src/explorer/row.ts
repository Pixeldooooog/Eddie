import { node } from "../dom.js";
import { icon } from "../shell/icons.js";
import type { Row } from "./branches.js";
import type { Explorer } from "./index.js";
export function rowElement(view: Explorer, row: Row, index: number, height: number) {
  const item = node("div", "tree-row");
  item.id = `tree-${index}`;
  item.role = "treeitem";
  item.dataset.kind = row.more ? "more" : row.entry.kind;
  item.setAttribute("aria-level", String(row.level + 1));
  item.setAttribute("aria-selected", String(view.cursor.selected.has(row.key)));
  item.style.top = `${index * height}px`;
  item.style.paddingLeft = `${8 + Math.min(16, row.level) * 13}px`;
  if (row.key === view.cursor.focus) {
    item.classList.add("caret");
    view.tree.setAttribute("aria-activedescendant", item.id);
  }
  if (row.more) item.append(icon("arrow", 12));
  else if (row.entry.kind === "directory") {
    item.setAttribute("aria-expanded", String(row.expanded));
    item.append(icon(row.expanded ? "arrow" : "chevron", 12), icon("folder", 15));
  } else item.append(fileBadge(row.entry.name));
  const duplicate =
    !row.path && view.project.state.roots.filter((r) => r.name === row.root.name).length > 1;
  const label = duplicate
    ? `${row.label} · ${view.project.state.roots.findIndex((r) => r.ticket.root === row.root.ticket.root) + 1}`
    : row.label;
  item.append(node("span", "truncate", label));
  if (row.hint) item.append(node("span", "hint-inline", row.hint));
  if (row.entry.ignored || row.entry.excluded) item.classList.add("dim");
  if (!row.level) item.classList.add("root");
  item.title = `${row.root.name}/${row.path} ${row.hint ?? ""}`;
  return item;
}
export function fileBadge(name: string) {
  const ext = name.split(".").at(-1)?.toLowerCase() ?? "";
  const badge = node(
    "span",
    "file-badge",
    (
      {
        ts: "TS",
        tsx: "TS",
        js: "JS",
        jsx: "JS",
        go: "Go",
        rs: "Rs",
        md: "M↓",
        py: "Py",
        html: "<>",
        css: "#",
        json: "{}",
        sql: "Sq",
        java: "Ja",
        swift: "Sw",
        cs: "C#",
      } as Record<string, string>
    )[ext] ?? "·",
  );
  badge.dataset.ext = ext;
  return badge;
}
