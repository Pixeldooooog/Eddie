export type Region = "left" | "editor" | "assistant" | "bottom";
export type Side = Exclude<Region, "editor">;
export interface Layout extends Record<Side, number> {
  version: 1;
  panels: Record<Side, boolean>;
  focus: Region;
  back: Region;
}
const sides = ["left", "assistant", "bottom"] as const;
export function initial(): Layout {
  return {
    version: 1,
    left: 250,
    assistant: 388,
    bottom: 214,
    panels: { left: true, assistant: true, bottom: false },
    focus: "editor",
    back: "editor",
  };
}
export function resize(current: Layout, key: Side, value: number): Layout {
  const min = { left: 164, assistant: 240, bottom: 110 };
  const max = { left: 560, assistant: 920, bottom: 640 };
  if (!Number.isFinite(value)) return current;
  return { ...current, [key]: Math.max(min[key], Math.min(max[key], Math.round(value))) };
}
export function restore(json: string | null): Layout {
  let result = initial();
  if (!json) return result;
  try {
    const data = JSON.parse(json);
    if (data?.version !== 1) return result;
    for (const key of sides) {
      if (typeof data.panels?.[key] !== "boolean" || !Number.isFinite(data[key])) return initial();
      result = resize(result, key, data[key]);
      result.panels[key] = data.panels[key];
    }
    return result;
  } catch {
    return initial();
  }
}
export function toggle(l: Layout, key: Region, show?: boolean): Layout {
  if (key === "editor") return { ...l, focus: key, back: "editor" };
  const open = show ?? !l.panels[key];
  const back = l.focus === key ? l.back : l.focus;
  return {
    ...l,
    panels: { ...l.panels, [key]: open },
    focus: open ? key : back !== "editor" && (!l.panels[back] || back === key) ? "editor" : back,
    back: open ? back : "editor",
  };
}
export function arrange(l: Layout, width: number) {
  const narrow = width < 904;
  const show = (s: Side) => l.panels[s] && (!narrow || l.focus === s);
  const visible: Region[] = [];
  const available = Math.max(0, width - 338);
  const total = (show("left") ? l.left : 0) + (show("assistant") ? l.assistant : 0);
  const scale = total > available ? available / total : 1;
  const left = show("left") ? Math.floor(l.left * scale) : 0;
  const assistant = show("assistant") ? Math.floor(l.assistant * scale) : 0;
  if (show("left")) visible.push("left");
  visible.push("editor");
  if (show("assistant")) visible.push("assistant");
  if (show("bottom")) visible.push("bottom");
  return {
    visible,
    narrow,
    left,
    assistant,
    editor: width - left - assistant,
    bottom: show("bottom") ? l.bottom : 0,
  };
}
export function cycle(l: Layout, width: number, step: 1 | -1): Region {
  const order = arrange(l, Math.max(904, width)).visible;
  return order[(order.indexOf(l.focus) + step + order.length) % order.length] ?? "editor";
}
