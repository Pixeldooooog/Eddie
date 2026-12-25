import type { EditorState, Text } from "@codemirror/state";

export const handler = "api/orders/handler.go";
export const service = "api/orders/service.go";
export const paths = [
  handler,
  service,
  "api/orders/testdata/order.json",
  "api/users/service.go",
  "web/orders/client.ts",
  "资料/带 空格.ts",
  "untracked.md",
] as const;
export type Files = Readonly<Record<string, string | null>>;
export type History = { head: string; index: string };
export type Project = { root: string; files: Files; history: History };

function object(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === "object" && !Array.isArray(value);
}

function contents(value: unknown): string {
  if (
    typeof value !== "string" ||
    value.includes("\0") ||
    value.split("\n", 514).length > 513 ||
    new TextEncoder().encode(value).length > 65536
  )
    throw new Error("sample.content");
  return value;
}

export function validateSnapshot(value: unknown, allowed: readonly string[] = paths): Files {
  if (!object(value) || Object.keys(value).length !== allowed.length)
    throw new Error("sample.files");
  return Object.fromEntries(
    allowed.map((path) => {
      if (!Object.hasOwn(value, path)) throw new Error("sample.files");
      const file = value[path];
      return [path, file === null ? null : contents(file)];
    }),
  );
}

export function project(value: unknown): Project {
  if (
    !object(value) ||
    typeof value.root !== "string" ||
    !value.root.startsWith("/") ||
    !value.root.endsWith("/S7/shop") ||
    value.root.length > 1024 ||
    !object(value.history)
  )
    throw new Error("sample.project");
  const files = validateSnapshot(value.files);
  if (Object.values(files).includes(null)) throw new Error("sample.files");
  return {
    root: value.root,
    files,
    history: { head: contents(value.history.head), index: contents(value.history.index) },
  };
}

export function capture(path: string, state: EditorState) {
  const { from, to, empty } = state.selection.main;
  if (empty) return null;
  const first = state.doc.lineAt(from).number;
  const last = state.doc.lineAt(to - 1).number;
  const lines = first === last ? String(first) : `${first}-${last}`;
  return { reference: `${path}:${lines}`, text: state.sliceDoc(from, to) };
}

export function position(doc: Text, line: number, column: number): number | null {
  if (!Number.isSafeInteger(line) || line < 1 || line > doc.lines) return null;
  const row = doc.line(line);
  if (!Number.isSafeInteger(column) || column < 1 || column > row.length + 1) return null;
  // A UTF-16 column in the middle of a surrogate pair is not a cursor stop.
  const unit = row.text.charCodeAt(column - 1);
  if (unit >= 0xdc00 && unit <= 0xdfff) return null;
  return row.from + column - 1;
}

export function sensitive(text: string) {
  return /(?:api[_-]?key|password|secret|token)\s*[:=]|-----BEGIN [\w ]*PRIVATE KEY-----|\bsk-[A-Za-z0-9_-]{10,}/i.test(
    text,
  );
}
