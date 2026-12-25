import type { Span } from "../../../../contracts/documents/index.js";
import {
  type Insert,
  type Panel,
  type Payload,
  type Reference,
  same,
} from "../../../../contracts/panels/index.js";

function disallowed(c: string) {
  const code = c.charCodeAt(0);
  return (
    code < 32 ||
    (code >= 127 && code <= 159) ||
    code === 0x2028 ||
    code === 0x2029 ||
    (code >= 0x202a && code <= 0x202e) ||
    (code >= 0x2066 && code <= 0x2069)
  );
}
export function clean(text: string) {
  return Array.from(text.replaceAll("\r\n", "\n"))
    .filter((c) => c === "\n" || c === "\t" || !disallowed(c))
    .join("");
}
function check(path: string) {
  if (
    !path ||
    path.length > 4096 ||
    path.includes("\\") ||
    /^[a-z]:/i.test(path) ||
    Array.from(path).some(disallowed) ||
    path.split("/").some((x) => !x || x === "." || x === ".." || x === "~")
  )
    throw "file.invalidPath";
}
export function reference(path: string, directory: boolean): Reference {
  if (!directory || path) check(path);
  return { path, directory, start: null, end: null, disk: null };
}
export function rangeOf({ start, end }: Span) {
  return {
    start: start.line + 1,
    end: end.line + 1 - Number(end.line > start.line && end.utf16 === 0),
  };
}
export function options(dirty: boolean, canSave: boolean) {
  if (!dirty) return ["插入路径", "插入选中正文"];
  return [...(canSave ? ["保存后插入路径"] : []), "插入选中正文"];
}
export function format(ref: Reference, cwd: string) {
  if (ref.path || !ref.directory) check(ref.path);
  if (cwd) check(cwd);
  const prefix = cwd ? cwd.split("/") : [];
  const rest = ref.path ? ref.path.split("/") : [];
  while (rest.length && prefix[0] === rest[0]) {
    rest.shift();
    prefix.shift();
  }
  const raw = [...prefix.map(() => ".."), ...rest].join("/") || ".";
  const path = /[\s"']/u.test(raw) ? JSON.stringify(raw) : raw;
  return (
    path +
    (ref.directory
      ? "/"
      : ref.start
        ? `:${ref.start}${ref.end !== ref.start ? `-${ref.end}` : ""}`
        : "")
  );
}
export function sensitive(text: string) {
  return /(?:^|[/\s])(?:\.env(?:$|[\s.])|id_(?:rsa|ed25519)|credentials(?:$|[./])|\.npmrc|\.netrc)|\.(?:pem|key|p12|pfx)(?:$|\s)|(?:api[_-]?key|password|secret|access[_-]?token|authorization)\s*[:=]|-----BEGIN .{0,24}PRIVATE KEY|(?:sk-|ghp_|github_pat_|AKIA)[\w-]{8,}/i.test(
    text,
  );
}
export function prepare(
  input: Payload,
  panel: Panel,
  current: Panel | undefined,
  bracketed: boolean,
) {
  if (!same(panel, current)) throw "command.stale";
  if (
    panel.provider === "shell" &&
    (input.source !== "clipboard" || input.references.length || input.text === null)
  )
    throw "command.forbidden";
  if (input.references.length > 64) throw "file.limit";
  const refs = input.references.map((r) => format(r, panel.cwd));
  const text = input.text === null ? null : clean(input.text);
  const preview = text ?? refs.join(" ");
  const bytes = new TextEncoder().encode(preview).length;
  if (!bytes || bytes > 16384) throw "file.limit";
  if (!bracketed && /[\n\t]/.test(preview)) throw "terminal.paste";
  const request: Insert = {
    ...input,
    panel,
    bracketed,
    text,
    sensitive: false,
    large: false,
    multiline: false,
  };
  return {
    request,
    preview,
    bytes,
    multiline: input.source === "clipboard" && /[\n\t]/.test(preview),
    long: bytes > 4096,
    changed: text !== input.text,
    sensitive: sensitive(preview) || input.references.some((r) => sensitive(r.path)),
  };
}
