import type { Region } from "./layout.js";
export interface Action {
  scope?: Region;
  id: string;
  title: string;
  key?: string;
  group?: string;
  keywords?: string;
  enabled?: () => boolean;
  run: () => unknown;
}
export function keyName(
  e: Pick<KeyboardEvent, "key" | "code" | "metaKey" | "ctrlKey" | "shiftKey" | "altKey">,
) {
  const key = e.code.startsWith("Key")
    ? e.code.slice(3)
    : e.code.startsWith("Digit")
      ? e.code.slice(5)
      : e.key.length === 1
        ? e.key.toUpperCase()
        : e.key;
  return [
    e.ctrlKey ? "⌃" : "",
    e.altKey ? "⌥" : "",
    e.shiftKey ? "⇧" : "",
    e.metaKey ? "⌘" : "",
    key,
  ].join("");
}
export class Shortcuts {
  readonly all = new Map<string, Action>();
  private bindings = new Map<string, Action[]>();
  readonly conflicts = new Set<string>();
  register(action: Action) {
    if (this.all.has(action.id)) throw Error("Duplicate command");
    this.all.set(action.id, action);
    if (action.key) {
      const list = this.bindings.get(action.key) ?? [];
      if (list.some((old) => !old.scope || !action.scope || old.scope === action.scope)) {
        this.conflicts.add(action.key);
        return false;
      }
      list.push(action);
      this.bindings.set(action.key, list);
    }
    return true;
  }
  resolve(key: string, region?: Region) {
    if (this.conflicts.has(key)) return;
    const action = this.bindings.get(key)?.find((item) => !item.scope || item.scope === region);
    if (action?.enabled?.() === false) return;
    return action;
  }
}
