import { type Frame, stack, type Variable, variables } from "../../../../contracts/tools/index.js";
import { node } from "../dom.js";
import { act, control, query } from "../shell/controls.js";

type Read = <T>(request: object, valid: (v: unknown) => v is T) => Promise<T>;
export class Inspector {
  readonly calls = node("div", "debug-list");
  readonly locals = node("div", "debug-list");
  private version = 0;
  private read: Read | undefined;
  constructor(readonly open: (f: Frame) => Promise<void>) {}
  clear() {
    this.version++;
    this.read = undefined;
    this.calls.replaceChildren();
    this.locals.replaceChildren();
  }
  async show(read: Read, thread: number | null = null) {
    this.clear();
    const token = this.version;
    this.read = read;
    const state = await read({ kind: "stack", thread }, stack);
    if (token !== this.version) return;
    const select = node("select", "");
    select.setAttribute("aria-label", "调试线程");
    for (const t of state.threads) {
      const item = node("option", "", t.name);
      item.value = String(t.id);
      item.selected = t.id === state.thread;
      select.append(item);
    }
    select.onchange = () => act(() => this.show(read, Number(select.value)));
    this.calls.append(select);
    for (const f of state.frames) {
      const caption = `${f.name} · ${f.path ?? "外部"}:${f.line}`;
      this.calls.append(control(caption, () => this.frame(f, true)));
    }
    const first = state.frames[0];
    if (first) await this.frame(first, true);
  }
  private async frame(frame: Frame, jump: boolean) {
    const read = this.read;
    if (!read) return;
    const token = ++this.version;
    this.locals.replaceChildren();
    if (jump && frame.path) act(() => this.open(frame));
    const values = await read({ kind: "scopes", frame: frame.id }, variables);
    if (token !== this.version) return;
    this.locals.append(
      control("求值…", async () => {
        const expression = await query(
          "在当前帧求值",
          "",
          "表达式可能执行代码并修改程序状态。仅对可信表达式执行。",
          "执行一次",
        );
        if (token !== this.version || !expression) throw "command.stale";
        const value = await read({ kind: "evaluate", frame: frame.id, expression }, variables);
        if (token === this.version && value[0])
          this.locals.prepend(this.entry({ ...value[0], name: expression }, token, 0));
      }),
    );
    for (const v of values) this.locals.append(this.entry(v, token, 0));
  }
  private entry(v: Variable, token: number, depth: number): HTMLElement {
    const label = `${v.name}${v.kind ? ` · ${v.kind}` : ""}${v.value ? ` = ${v.value}` : ""}`;
    if (!v.reference || depth >= 16) return node("pre", "debug-value", label);
    const item = node("details", "");
    const rows = node("div", "debug-indent");
    const more = control("下一页", () => load());
    let busy = false,
      start = 0;
    const load = async () => {
      if (!this.read || token !== this.version || busy) return;
      busy = true;
      try {
        const values = await this.read(
          { kind: "variables", reference: v.reference, start },
          variables,
        );
        if (token !== this.version) return;
        rows.replaceChildren();
        for (const child of values) rows.append(this.entry(child, token, depth + 1));
        if (!values.length) rows.append(node("p", "hint", "没有更多变量"));
        if (start)
          rows.append(
            control("上一页", () => {
              start = Math.max(0, start - values.length - 200);
              return load();
            }),
          );
        start += values.length;
        if (values.length === 200 && start < 100000) rows.append(more);
      } finally {
        busy = false;
      }
    };
    item.append(node("summary", "debug-value", label), rows);
    item.ontoggle = () => {
      if (item.open && !rows.childElementCount) act(load);
    };
    return item;
  }
}
