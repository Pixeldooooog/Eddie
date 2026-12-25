import type { Revision } from "../documents/index.js";
import { number, string } from "../files/index.js";
import { object, type Ticket, ticket } from "../workspace/index.js";

export const providers = {
  claude: "Claude Code",
  codex: "Codex",
  custom: "其他 CLI",
  shell: "终端",
};
export type Provider = keyof typeof providers;
export interface Panel {
  version: 1;
  ticket: Ticket;
  id: string;
  serial: number;
  provider: Provider;
  cwd: string;
}
export interface Launch {
  ticket: Ticket;
  provider: Provider;
  cwd: string;
  resume: boolean;
  custom: string | null;
  cols: number;
  rows: number;
}
export type Capabilities = {
  provider: Provider;
  available: boolean;
  resume: boolean;
  selection: boolean;
  mode: string;
};
export type Keyboard = { type: "key"; data: string } | { type: "return" };
export type Reference = {
  path: string;
  directory: boolean;
  start: number | null;
  end: number | null;
  disk: Revision | null;
};
export type Source =
  "tree" | "selection" | "clipboard" | "diff" | "diagnostic" | "terminal" | "commit" | "file";
export type Payload = { source: Source; references: Reference[]; text: string | null };
export type Insert = Payload & {
  panel: Panel;
  bracketed: boolean;
  sensitive: boolean;
  large: boolean;
  multiline: boolean;
};
export type Link = { panel: Panel; path: string; line: number; column: number };
export type Located = { paths: string[]; outside: boolean; line: number; column: number };
export type Output = { data: number[]; exited: boolean; code: number | null };
function provider(x: unknown): x is Provider {
  return string(x) && Object.hasOwn(providers, x);
}
export function panel(v: unknown): v is Panel {
  return (
    object(v) &&
    v.version === 1 &&
    ticket(v.ticket) &&
    string(v.id) &&
    /^[\w-]{1,80}$/.test(v.id) &&
    number(v.serial) &&
    v.serial > 0 &&
    provider(v.provider) &&
    string(v.cwd)
  );
}
export function same(a: Panel, b?: Panel) {
  return (
    !!b &&
    a.id === b.id &&
    a.serial === b.serial &&
    a.provider === b.provider &&
    a.cwd === b.cwd &&
    a.ticket.token === b.ticket.token &&
    a.ticket.generation === b.ticket.generation &&
    a.ticket.window === b.ticket.window &&
    a.ticket.root === b.ticket.root &&
    a.ticket.workspace === b.ticket.workspace
  );
}
export function capabilities(v: unknown): v is Capabilities[] {
  return (
    Array.isArray(v) &&
    v.length <= 4 &&
    v.every(
      (x) =>
        object(x) &&
        provider(x.provider) &&
        typeof x.available === "boolean" &&
        typeof x.resume === "boolean" &&
        typeof x.selection === "boolean" &&
        string(x.mode),
    )
  );
}
export function output(v: unknown): v is Output {
  return (
    object(v) &&
    Array.isArray(v.data) &&
    v.data.length <= 16384 &&
    v.data.every((b) => number(b) && b <= 255) &&
    typeof v.exited === "boolean" &&
    (v.code === null || Number.isSafeInteger(v.code))
  );
}
export function located(v: unknown): v is Located {
  return (
    object(v) &&
    number(v.line) &&
    number(v.column) &&
    typeof v.outside === "boolean" &&
    Array.isArray(v.paths) &&
    v.paths.length <= 32 &&
    v.paths.every(string)
  );
}
