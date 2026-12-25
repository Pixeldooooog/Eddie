import { number, string } from "../files/index.js";
import { object, type Ticket, ticket } from "../workspace/index.js";
export const adapters = { lldb: "LLDB", delve: "Delve", python: "debugpy" } as const;
export type Adapter = keyof typeof adapters;
export type DebugSession = {
  version: 1;
  id: string;
  ticket: Ticket;
  serial: number;
  adapter: Adapter;
};
export type Breakpoint = { path: string; line: number; condition: string | null };
export type Config = {
  adapter: Adapter;
  program: string;
  cwd: string;
  args: string[];
  env: Record<string, string>;
  stopOnEntry: boolean;
  breakpoints: Breakpoint[];
};
export type Frame = { id: number; name: string; path: string | null; line: number; column: number };
export type Variable = { name: string; value: string; kind: string; reference: number };
export type DebugState = "starting" | "running" | "stopped" | "exited" | "failed";
export const stepNames = {
  continue: "继续",
  pause: "暂停",
  next: "单步跳过",
  into: "进入",
  out: "跳出",
} as const;
export type Step = keyof typeof stepNames;
export function allowed(step: Step, state: DebugState) {
  return step === "pause" ? state === "running" : state === "stopped";
}
export function debugSession(v: unknown): v is DebugSession {
  return (
    object(v) &&
    Object.keys(v).length === 5 &&
    v.version === 1 &&
    string(v.id) &&
    v.id.length > 0 &&
    number(v.serial) &&
    v.serial > 0 &&
    ticket(v.ticket) &&
    string(v.adapter) &&
    Object.hasOwn(adapters, v.adapter)
  );
}
export function frame(v: unknown): v is Frame {
  return (
    object(v) &&
    Number.isSafeInteger(v.id) &&
    string(v.name) &&
    (v.path === null || string(v.path)) &&
    number(v.line) &&
    number(v.column)
  );
}
export function variable(v: unknown): v is Variable {
  return object(v) && string(v.name) && string(v.value) && string(v.kind) && number(v.reference);
}
