import { type Hunk, hunks } from "../changes/index.js";
import { number, string } from "../files/index.js";
import { object } from "../workspace/index.js";
export type Entry = {
  path: string;
  old: string | null;
  index: string;
  stage: string | null;
  work: string;
  conflict: boolean;
  submodule: boolean;
};
export type GitStatus = { branch: string; head: string | null; entries: Entry[]; skipped: number };
export type Commit = { hash: string; author: string; at: number; subject: string };
export type Blame = { commit: Commit; path: string; line: number };
export type Branch = { name: string; hash: string; current: boolean; occupied: boolean };
export type Stage = {
  version: 1;
  id: string;
  path: string;
  hunks: Hunk[];
  whole: boolean;
  unstage: boolean;
  conflict: boolean;
  detail: string;
};
export type Plan = {
  version: 1;
  id: string;
  head: string | null;
  branch: string;
  files: string[];
  summary: string;
  diff: string;
};
export const oid = (v: unknown): v is string =>
  string(v) && /^(?:[a-f0-9]{40}|[a-f0-9]{64})$/.test(v);
export function gitStatus(v: unknown): v is GitStatus | null {
  return (
    v === null ||
    (object(v) &&
      string(v.branch) &&
      (v.head === null || oid(v.head)) &&
      number(v.skipped) &&
      Array.isArray(v.entries) &&
      v.entries.length <= 100000 &&
      v.entries.every(
        (x: unknown) =>
          object(x) &&
          string(x.path) &&
          (x.old === null || string(x.old)) &&
          string(x.index) &&
          string(x.work) &&
          (x.stage === null || oid(x.stage)) &&
          typeof x.conflict === "boolean" &&
          typeof x.submodule === "boolean",
      ))
  );
}
export function commit(v: unknown): v is Commit {
  return (
    object(v) && oid(v.hash) && string(v.author) && Number.isSafeInteger(v.at) && string(v.subject)
  );
}
export function blame(v: unknown): v is Blame {
  return object(v) && commit(v.commit) && string(v.path) && number(v.line);
}
export function branch(v: unknown): v is Branch {
  return (
    object(v) &&
    string(v.name) &&
    oid(v.hash) &&
    typeof v.current === "boolean" &&
    typeof v.occupied === "boolean"
  );
}
export function stage(v: unknown): v is Stage {
  return (
    object(v) &&
    v.version === 1 &&
    string(v.id) &&
    string(v.path) &&
    hunks(v.hunks) &&
    typeof v.whole === "boolean" &&
    typeof v.unstage === "boolean" &&
    typeof v.conflict === "boolean" &&
    string(v.detail)
  );
}
export function plan(v: unknown): v is Plan {
  return (
    object(v) &&
    v.version === 1 &&
    string(v.id) &&
    (v.head === null || oid(v.head)) &&
    string(v.branch) &&
    Array.isArray(v.files) &&
    v.files.length <= 100000 &&
    v.files.every(string) &&
    string(v.summary) &&
    string(v.diff)
  );
}
