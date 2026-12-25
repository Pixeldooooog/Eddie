import type { Kind } from "../../../../contracts/files/index.js";

export function visibleRows(
  count: number,
  scroll: number,
  height: number,
  row: number,
): [number, number] {
  const at = Math.max(0, Math.min(count, Math.floor(scroll / row)));
  return [Math.max(0, at - 9), Math.min(count, at + Math.ceil(height / row) + 10)];
}

export type Gesture = "arrow" | "single" | "double" | "enter";
export function openMode(gesture: Gesture, kind: Kind) {
  if (kind !== "file") return null;
  const pin = gesture === "double" || gesture === "enter";
  return { pin, focus: pin };
}

export class TreeCursor {
  focus = "";
  term = "";
  selected = new Set<string>();
  private keys: string[] = [];
  private anchor = "";
  private saved:
    | { anchor: string; focus: string; selected: Set<string>; scroll: number }
    | undefined;
  replace(keys: string[]) {
    const at = Math.max(this.keys.indexOf(this.focus), 0);
    this.keys = keys;
    const active = new Set(keys);
    if (!active.has(this.focus)) this.focus = keys[Math.min(at, keys.length - 1)] ?? "";
    if (!active.has(this.anchor)) this.anchor = this.focus;
    for (const id of this.selected) if (!active.has(id)) this.selected.delete(id);
    if (!this.selected.size && this.focus) this.selected.add(this.focus);
  }
  select(key: string, extend = false, individual = false) {
    const at = this.keys.indexOf(key);
    if (at === -1) return;
    this.focus = key;
    if (extend) {
      const start = Math.max(0, this.keys.indexOf(this.anchor));
      this.selected = new Set(this.keys.slice(Math.min(at, start), Math.max(at, start) + 1));
    } else {
      this.anchor = key;
      if (!individual) this.selected.clear();
      if (individual && this.selected.has(key) && this.selected.size > 1) this.selected.delete(key);
      else this.selected.add(key);
    }
  }
  move(by: number, extend = false) {
    const index = Math.max(0, Math.min(this.keys.length - 1, this.keys.indexOf(this.focus) + by));
    this.select(this.keys[index] ?? "", extend);
    return this.focus;
  }
  filter(query: string, scroll: number) {
    const term = query.trim().toLowerCase();
    if (term && !this.saved) {
      this.saved = {
        anchor: this.anchor,
        focus: this.focus,
        selected: new Set(this.selected),
        scroll,
      };
    }
    this.term = term;
    if (!term && this.saved) {
      const old = this.saved;
      this.anchor = old.anchor;
      this.focus = old.focus;
      this.selected = old.selected;
      this.saved = undefined;
      return old.scroll;
    }
    return 0;
  }
}
