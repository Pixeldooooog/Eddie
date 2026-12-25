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

export interface Tool {
  adapter: Adapter;
  path: string | null;
}
export interface DebugPreview {
  session: DebugSession;
  view: {
    adapter: Adapter;
    tool: string;
    flags: string[];
    program: string;
    cwd: string;
    args: string[];
    environment: string[];
    breakpoints: Breakpoint[];
    stopOnEntry: boolean;
  };
}
export interface DebugReport {
  state: DebugState;
  stop: number;
  thread: number | null;
  reason: string;
  output: string;
  clipped: boolean;
  breakpoints: { path: string; line: number; actual: number; verified: boolean }[];
}
export interface Stack {
  threads: { id: number; name: string }[];
  thread: number;
  frames: Frame[];
}
const known = (v: unknown): v is Adapter => string(v) && Object.hasOwn(adapters, v);
function strings(x: unknown): x is string[] {
  return Array.isArray(x) && x.length <= 128 && x.every(string);
}
export function tools(v: unknown): v is Tool[] {
  return (
    Array.isArray(v) &&
    v.length === 3 &&
    v.every((x) => object(x) && known(x.adapter) && (x.path === null || string(x.path)))
  );
}
export function points(v: unknown): v is Breakpoint[] {
  return (
    Array.isArray(v) &&
    v.length <= 256 &&
    v.every(
      (b) =>
        object(b) &&
        string(b.path) &&
        number(b.line) &&
        b.line > 0 &&
        (b.condition === null || string(b.condition)),
    )
  );
}
export function debugPreview(v: unknown): v is DebugPreview {
  if (!object(v) || !debugSession(v.session) || !object(v.view)) return false;
  const d = v.view;
  return (
    d.adapter === v.session.adapter &&
    string(d.tool) &&
    strings(d.flags) &&
    string(d.program) &&
    string(d.cwd) &&
    strings(d.args) &&
    strings(d.environment) &&
    points(d.breakpoints) &&
    typeof d.stopOnEntry === "boolean"
  );
}
export function report(v: unknown): v is DebugReport {
  return (
    object(v) &&
    ["starting", "running", "stopped", "failed", "exited"].includes(String(v.state)) &&
    number(v.stop) &&
    (v.thread === null || number(v.thread)) &&
    string(v.reason) &&
    string(v.output) &&
    typeof v.clipped === "boolean" &&
    Array.isArray(v.breakpoints) &&
    v.breakpoints.length <= 256 &&
    v.breakpoints.every(
      (b) =>
        object(b) &&
        string(b.path) &&
        number(b.line) &&
        number(b.actual) &&
        typeof b.verified === "boolean",
    )
  );
}
export function stack(v: unknown): v is Stack {
  return (
    object(v) &&
    number(v.thread) &&
    Array.isArray(v.threads) &&
    v.threads.length <= 128 &&
    v.threads.every((t) => object(t) && string(t.name) && number(t.id)) &&
    Array.isArray(v.frames) &&
    v.frames.length <= 100 &&
    v.frames.every(frame)
  );
}
export function variables(v: unknown): v is Variable[] {
  return Array.isArray(v) && v.length <= 200 && v.every(variable);
}
