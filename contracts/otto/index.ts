import { object } from "../workspace/index.js";
import entries from "./registry.json" with { type: "json" };
export const registry = entries;
export type Focus = "editor" | "terminal" | "other";
export type Scope = "user" | "project" | "local";
export type Value = string | boolean | number;
export type Source = { scope: Scope | "default" | "environment" | "argument"; value: Value };
export type Binding = {
  window: string;
  generation: number;
  root: string | null;
  key: string;
  scope: Scope;
};
export type Projection = {
  version: 1;
  token: string;
  scope: Scope;
  key: string;
  file: string;
  previous: Value | null;
  next: Value | null;
  before: Source;
  after: Source;
  seconds: number;
  restart: boolean;
};
export type Receipt<T> = { version: 1; undo: string | null; result: T };
export type Suggestion =
  | { id: "settings.open" | "settings.inspect"; key: string }
  | { id: "settings.search" | "commands.search" | "workspace.recent"; query: string }
  | { id: "settings.preview"; key: string; scope: Scope; value: Value | null }
  | { id: "layout.preview"; position: "bottom" | "right" }
  | { id: "editor.reveal" | "services.inspect" }
  | { id: "language.inspect"; language: string };
export type Response = { version: 1; origin: "local" | "otto"; suggestions: Suggestion[] };
const safe = (s: unknown): s is string =>
  typeof s === "string" && s.length <= 180 && !Array.from(s).some((c) => c.charCodeAt(0) < 32);
export function suggestion(v: unknown): v is Suggestion {
  if (!object(v)) return false;
  const exact = (...keys: string[]) =>
    Object.keys(v).length === keys.length + 1 && keys.every((k) => Object.hasOwn(v, k));
  switch (v.id) {
    case "settings.open":
    case "settings.inspect":
      return exact("key") && safe(v.key);
    case "settings.search":
    case "commands.search":
    case "workspace.recent":
      return exact("query") && safe(v.query);
    case "settings.preview":
      return (
        exact("key", "scope", "value") &&
        safe(v.key) &&
        (v.scope === "user" || v.scope === "project" || v.scope === "local") &&
        (v.value === null ||
          typeof v.value === "boolean" ||
          Number.isSafeInteger(v.value) ||
          safe(v.value))
      );
    case "layout.preview":
      return exact("position") && (v.position === "bottom" || v.position === "right");
    case "editor.reveal":
    case "services.inspect":
      return exact();
    case "language.inspect":
      return exact("language") && safe(v.language);
    default:
      return false;
  }
}
export function response(v: unknown): v is Response {
  return (
    object(v) &&
    v.version === 1 &&
    (v.origin === "local" || v.origin === "otto") &&
    Array.isArray(v.suggestions) &&
    v.suggestions.length <= 16 &&
    v.suggestions.every(suggestion)
  );
}
