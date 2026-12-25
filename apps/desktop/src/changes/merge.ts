import { type Hunk, hunks } from "../../../../contracts/changes/index.js";
import type { Document as Data } from "../../../../contracts/documents/index.js";
import type { DocumentTab } from "../editor/document.js";
import { request } from "../ipc.js";
import { status } from "../shell/controls.js";
import { inspectBlocks } from "./blocks.js";

export function combine(original: string, diff: Hunk[], choices: number[]) {
  const offsets = [0];
  for (const item of original.matchAll(/\r\n?|\n/g)) offsets.push(item.index + item[0].length);
  if (offsets.at(-1) !== original.length) offsets.push(original.length);
  let start = 0;
  const parts: string[] = [];
  for (const index of choices) {
    const h = diff[index];
    const offset = h && offsets[h.old];
    if (!h || offset === undefined || offset < start || !original.startsWith(h.removed, offset))
      throw "change.conflict";
    parts.push(original.slice(start, offset), h.added);
    start = offset + h.removed.length;
  }
  return parts.join("") + original.slice(start);
}
export async function merge(tab: DocumentTab, disk: Data, local: string) {
  const changes = await request(
    "textDiff",
    { ticket: tab.location.ticket, original: disk.text, local },
    hunks,
  );
  if (!changes.length) {
    status("内容相同，可直接采用磁盘版本");
    return;
  }
  const [result] = await inspectBlocks(
    [
      {
        path: tab.target.path,
        hunks: changes,
        parent: "",
        disk: disk.disk,
        reason: null,
        reversible: false,
      },
    ],
    {
      title: "选择要保留的本地编辑",
      message:
        "左侧为当前磁盘，右侧为本地内容。所选块采用右侧，未选块保留左侧。确认后只替换编辑区，核对后再保存。",
      action: "合并到编辑区",
    },
  );
  if (result) return combine(disk.text, changes, result.hunks);
}
