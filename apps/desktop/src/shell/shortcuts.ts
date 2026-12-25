export interface Action {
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
  private bindings = new Map<string, string>();
  readonly conflicts = new Set<string>();
  register(action: Action) {
    if (this.all.has(action.id)) throw Error("Duplicate command");
    this.all.set(action.id, action);
    if (action.key) {
      if (this.bindings.has(action.key)) {
        this.conflicts.add(action.key);
        return false;
      }
      this.bindings.set(action.key, action.id);
    }
    return true;
  }
  resolve(key: string) {
    const id = this.bindings.get(key);
    if (!id || this.conflicts.has(key)) return;
    const action = this.all.get(id);
    if (action?.enabled?.() === false) return;
    return action;
  }
}
