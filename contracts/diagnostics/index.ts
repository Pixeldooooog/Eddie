import { object } from "../workspace/index.js";
export type Report = {
  version: 1;
  processes: number;
  missing: number;
  hostPhysical: number | null;
  languageServices: number;
  busy: number;
};
export function report(v: unknown): v is Report {
  if (!object(v) || Object.keys(v).length !== 6 || v.version !== 1) return false;
  const count = (x: unknown, n: number): x is number =>
    typeof x === "number" && Number.isSafeInteger(x) && x >= 0 && x <= n;
  return (
    count(v.processes, 512) &&
    v.processes > 0 &&
    count(v.missing, v.processes) &&
    count(v.languageServices, 4) &&
    count(v.busy, v.processes) &&
    (v.hostPhysical === null ||
      (count(v.hostPhysical, Number.MAX_SAFE_INTEGER) && v.hostPhysical > 0))
  );
}
