import type { Panel, Payload } from "../../../../contracts/panels/index.js";
import { same } from "../../../../contracts/panels/index.js";
import { request } from "../ipc.js";
import { ask, status } from "../shell/controls.js";
import type { ConsoleView } from "../terminal/index.js";
import { prepare } from "./rules.js";

export type Endpoint = {
  panel: Panel;
  label: string;
  view: ConsoleView;
  selected: () => boolean;
  focus: () => void;
};

export async function deliver(endpoint: Endpoint, body: Payload, verify = () => true) {
  const { panel, view, label } = endpoint;
  const check = () => {
    if (!verify() || !endpoint.selected() || !same(panel, view.running)) throw "command.stale";
  };
  check();
  const plan = prepare(body, panel, view.running, view.term.modes.bracketedPasteMode);
  const { request: input } = plan;
  const { multiline } = plan;
  const tool = ["commit", "diff", "diagnostic", "terminal"].includes(body.source);
  if (tool || plan.long || plan.changed || multiline || plan.sensitive) {
    const why = [
      tool ? "仅插入以下选中内容，请核对目标" : "",
      plan.sensitive ? "可能包含密钥或敏感路径，请检查" : "",
      plan.changed ? "已移除控制字符或标准化换行" : "",
      multiline ? "多行或制表符粘贴" : "",
      plan.long ? "较长内容" : "",
    ].filter(Boolean);
    const answer = await ask(
      `插入到 ${label}？`,
      `${why.join(" · ")} · ${plan.bytes.toLocaleString()} B\n\n${plan.preview}`,
      ["仅插入，不提交"],
    );
    if (answer !== 0) throw "command.cancelled";
    input.large = plan.long;
    input.multiline = multiline;
    input.sensitive = plan.sensitive;
  }
  check();
  await view.enqueue(panel, () => {
    check();
    if (input.bracketed !== view.term.modes.bracketedPasteMode) throw "terminal.paste";
    return request("panel", { action: "insert", request: input }, (v): v is true => v === true);
  });
  if (endpoint.selected() && view.running === panel) endpoint.focus();
  status(`已写入 ${label} · 核对后自行提交`);
}
