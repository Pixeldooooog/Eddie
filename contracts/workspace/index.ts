export const version = 1;
export interface Ticket {
  version: typeof version;
  window: string;
  workspace: string;
  generation: number;
  root: string;
  token: string;
}
export interface Root {
  name: string;
  singleFile: boolean;
  trusted: boolean;
  ticket: Ticket;
}
export interface Workspace {
  version: typeof version;
  window: string;
  id: string;
  generation: number;
  roots: Root[];
}
export interface Location {
  ticket: Ticket;
  path: string;
}
export type Access = "browse" | "edit" | "execute";
export function object(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}
function id(value: unknown): value is string {
  return typeof value === "string" && /^[\w-]{1,80}$/.test(value);
}
function generation(value: unknown): value is number {
  return typeof value === "number" && Number.isInteger(value) && value >= 0 && value <= 0xffffffff;
}
export function ticket(v: unknown): v is Ticket {
  return (
    object(v) &&
    Object.keys(v).length === 6 &&
    v.version === version &&
    id(v.window) &&
    id(v.workspace) &&
    generation(v.generation) &&
    id(v.root) &&
    id(v.token)
  );
}
export function workspace(v: unknown): v is Workspace {
  if (
    !object(v) ||
    v.version !== version ||
    !generation(v.generation) ||
    !id(v.window) ||
    !id(v.id) ||
    !Array.isArray(v.roots) ||
    v.roots.length > 32 ||
    Object.keys(v).length !== 5
  )
    return false;
  const ids = new Set<string>();
  return v.roots.every((r: unknown) => {
    if (
      !object(r) ||
      Object.keys(r).length !== 4 ||
      typeof r.name !== "string" ||
      typeof r.singleFile !== "boolean" ||
      typeof r.trusted !== "boolean" ||
      !ticket(r.ticket)
    )
      return false;
    const t = r.ticket;
    if (
      t.window !== v.window ||
      t.workspace !== v.id ||
      t.generation !== v.generation ||
      ids.has(t.root)
    )
      return false;
    ids.add(t.root);
    return true;
  });
}
export function active(w: Workspace, t: Ticket) {
  return (
    t.window === w.window &&
    t.generation === w.generation &&
    t.workspace === w.id &&
    w.roots.some((r) => r.ticket.root === t.root && r.ticket.token === t.token)
  );
}
