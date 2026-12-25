import { type Files, type History, service } from "./sample.js";

export type Change = { path: string; label: string; before: string | null; after: string | null };
type Row = { old: number | null; next: number | null; sign: "+" | "-" | " "; raw: string };

export function changes(initial: Files, current: Files, history: History) {
  const existing: Change[] = [
    { path: service, label: "HEAD → 暂存区", before: history.head, after: history.index },
    {
      path: service,
      label: "暂存区 → 启动时",
      before: history.index,
      after: initial[service] ?? null,
    },
    {
      path: "untracked.md",
      label: "启动时未跟踪",
      before: null,
      after: initial["untracked.md"] ?? null,
    },
  ];
  const since: Change[] = [];
  for (const [path, before] of Object.entries(initial)) {
    const after = current[path] ?? null;
    if (before !== after)
      since.push({ path, label: after === null ? "已删除" : "启动时 → 当前", before, after });
  }
  return { existing, since };
}

function lines(text: string) {
  // Keep terminators to distinguish CRLF and a missing last newline.
  const rows = text.match(/[^\n]*\n|[^\n]+$/g) ?? [];
  if (rows.length > 513 || (rows.length === 513 && text.endsWith("\n")))
    throw new Error("diff.large");
  return rows;
}

// The seven S7 files are capped at 64 KiB and 512 newline characters.
export function lineDiff(before: string, after: string): Row[] {
  const a = lines(before),
    b = lines(after);
  const stride = b.length + 1;
  const lengths = new Uint16Array((a.length + 1) * stride);
  const count = (i: number, j: number) => lengths[i * stride + j] ?? 0;
  for (let i = a.length - 1; i >= 0; i--) {
    for (let j = b.length - 1; j >= 0; j--) {
      lengths[i * stride + j] =
        a[i] === b[j] ? 1 + count(i + 1, j + 1) : Math.max(count(i + 1, j), count(i, j + 1));
    }
  }
  const rows: Row[] = [];
  let i = 0,
    j = 0;
  while (i < a.length || j < b.length) {
    const left = a[i],
      right = b[j];
    if (left !== undefined && left === right)
      rows.push({ sign: " ", old: ++i, next: ++j, raw: left });
    else if (left !== undefined && (right === undefined || count(i + 1, j) >= count(i, j + 1)))
      rows.push({ sign: "-", old: ++i, next: null, raw: left });
    else if (right !== undefined) rows.push({ sign: "+", old: null, next: ++j, raw: right });
  }
  return rows;
}
