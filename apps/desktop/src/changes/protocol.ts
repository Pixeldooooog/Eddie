import { type Comparison, type Receipt, receipt } from "../../../../contracts/changes/index.js";
import { number, string } from "../../../../contracts/files/index.js";
import { object, type Root } from "../../../../contracts/workspace/index.js";
import { request } from "../ipc.js";

export const call = <T>(root: Root, query: object, guard: (v: unknown) => v is T) =>
  request("changes", { ticket: root.ticket, query }, guard);
export const ok = (v: unknown): v is true => v === true;
export type RecordInfo = {
  id: string;
  git: boolean;
  overlap: boolean;
  skipped: number;
  at: number;
};
export function info(v: unknown): v is RecordInfo {
  return (
    object(v) &&
    string(v.id) &&
    typeof v.git === "boolean" &&
    typeof v.overlap === "boolean" &&
    number(v.skipped) &&
    number(v.at)
  );
}
export function response(v: unknown): v is { code: null | "change.partial"; receipt: Receipt } {
  return (
    object(v) && receipt(v.receipt) && v.code === (v.receipt.complete ? null : "change.partial")
  );
}
export type PickBlocks = { path: string; hunks: number[] };
export function selections(rows: Comparison[], selected: Set<string>): PickBlocks[] {
  return rows.flatMap(({ path, hunks }, index) => {
    const picks = hunks.flatMap((_, i) => (selected.has(`${index}/${i}`) ? [i] : []));
    return picks.length || (!hunks.length && selected.has(`${index}/0`))
      ? [{ path, hunks: picks }]
      : [];
  });
}
export function allBlocks(rows: Comparison[]) {
  return new Set(
    rows.flatMap((row, index) =>
      Array.from({ length: Math.max(1, row.hunks.length) }, (_, i) => `${index}/${i}`),
    ),
  );
}
