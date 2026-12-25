import { object } from "../workspace/index.js";
export type Kind = "file" | "directory" | "link" | "other";
export type Entry = {
  name: string;
  id: string;
  kind: Kind;
  hidden: boolean;
  ignored: boolean;
  excluded: boolean;
};
export type Visibility = { hidden: boolean; ignored: boolean; excluded: boolean };
export type Page = {
  version: 1;
  entries: Entry[];
  revision: string;
  total: number;
  offset: number;
  skipped: number;
};
export type Events = { sequence: number; changed: string[]; overflow: boolean };
export type Hit = {
  path: string;
  line: number;
  column: number;
  end: number;
  text: string;
  source: string;
};
export type Batch = {
  version: 1;
  query: string;
  hits: Hit[];
  scanned: number;
  skipped: number;
  done: boolean;
  truncated: boolean;
};
export const number = (v: unknown): v is number =>
  typeof v === "number" && Number.isSafeInteger(v) && v >= 0;
export const string = (v: unknown): v is string => typeof v === "string";
export function entry(v: unknown): v is Entry {
  return (
    object(v) &&
    string(v.name) &&
    v.name.length > 0 &&
    !v.name.includes("/") &&
    v.name !== ".." &&
    v.name !== "." &&
    string(v.id) &&
    ["file", "directory", "link", "other"].includes(String(v.kind)) &&
    [v.hidden, v.ignored, v.excluded].every((x) => typeof x === "boolean")
  );
}
export function page(v: unknown): v is Page {
  return (
    object(v) &&
    v.version === 1 &&
    string(v.revision) &&
    number(v.offset) &&
    number(v.total) &&
    number(v.skipped) &&
    Array.isArray(v.entries) &&
    v.entries.length <= 256 &&
    v.offset + v.entries.length <= v.total &&
    v.entries.every(entry)
  );
}
export function events(v: unknown): v is Events {
  return (
    object(v) &&
    number(v.sequence) &&
    typeof v.overflow === "boolean" &&
    Array.isArray(v.changed) &&
    v.changed.every(string)
  );
}
export function hit(v: unknown): v is Hit {
  return (
    object(v) &&
    string(v.path) &&
    number(v.line) &&
    number(v.column) &&
    number(v.end) &&
    v.end >= v.column &&
    string(v.text) &&
    string(v.source)
  );
}
export function batch(v: unknown): v is Batch {
  return (
    object(v) &&
    v.version === 1 &&
    string(v.query) &&
    number(v.scanned) &&
    number(v.skipped) &&
    typeof v.done === "boolean" &&
    typeof v.truncated === "boolean" &&
    Array.isArray(v.hits) &&
    v.hits.length <= 256 &&
    v.hits.every(hit)
  );
}
