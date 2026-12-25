import type { ILink, Terminal } from "@xterm/xterm";
import { type Link, located, type Panel } from "../../../../contracts/panels/index.js";
import type { Root } from "../../../../contracts/workspace/index.js";
import { picker } from "../commands/palette.js";
import { node } from "../dom.js";
import type { Editor } from "../editor/index.js";
import { request } from "../ipc.js";
import { type Cell, hoveredLine } from "../links.js";
import type { Agents, Session } from "../panels/index.js";
import { act, ask, control, dialog, status } from "../shell/controls.js";

type Candidate = Omit<Link, "panel"> & { text: string; range: ILink["range"] };
const boundary =
  /(?:^|[\s([{"'`*，。（【「“‘])(?:"([^"\r\n]{1,1024})"|'([^'\r\n]{1,1024})'|`([^`\r\n]{1,1024})`|((?:\/?[\p{L}\p{N}_.@+~-]+\/)*[\p{L}\p{N}_@+~-][\p{L}\p{N}_.@+~-]*\.[\p{L}\p{N}_+-]{1,20}))(?:(?::|#L)([1-9]\d{0,7})(?:([:-])([1-9]\d{0,7}))?)?(?=$|[\s)\]}"'`*,;，。；）】」”’:]|\.(?=\s|$))/gu;
export function candidates(cells: Cell[]): Candidate[] {
  if (!cells.length || cells.length > 4096) return [];
  const positions: Cell[] = [];
  let raw = "";
  for (const c of cells) {
    const chars = c.text || " ";
    if (raw.length + chars.length > 4096) return [];
    raw += chars;
    for (let i = 0; i < chars.length; i++) positions.push(c);
  }
  const matches: Candidate[] = [];
  for (const m of raw.matchAll(boundary)) {
    const path = m[1] ?? m[2] ?? m[3] ?? m[4];
    if (
      !path ||
      path.length > 1024 ||
      path.includes("://") ||
      path.includes("\\") ||
      !/[./]/.test(path)
    )
      continue;
    const n = Number(m[5] ?? 1);
    if (m[6] === "-" && Number(m[7]) < n) continue;
    const quoted = m[4] === undefined;
    const startAt = m.index + m[0].indexOf(path) - (quoted ? 1 : 0);
    const stop = m.index + m[0].length;
    const first = positions[startAt],
      last = positions[stop - 1];
    if (!first || !last) continue;
    const text = raw.slice(startAt, stop);
    matches.push({
      path,
      text,
      line: n - 1,
      column: m[6] === ":" ? Number(m[7]) - 1 : 0,
      range: {
        start: { x: first.x, y: first.y },
        end: { x: last.x + last.width - 1, y: last.y },
      },
    });
    if (matches.length === 12) break;
  }
  return matches;
}

async function outside(link: Link) {
  if (
    (await ask("项目外的文件", `${link.path}\n请通过系统选择器选择同一文件，仅在此处预览。`, [
      "选择文件",
    ])) !== 0
  )
    return;
  const text = await request("readExternal", link, (v): v is string => typeof v === "string");
  const { box, content } = dialog(`只读 · ${link.path}`, "comparison");
  const lines = text.split(/\r\n?|\n/);
  const preview = node(
    "pre",
    "description",
    lines
      .slice(Math.max(0, link.line - 20), link.line + 40)
      .map(
        (s, i) =>
          `${i + Math.max(0, link.line - 20) === link.line ? "›" : " "} ${i + 1 + Math.max(0, link.line - 20)}   ${s}`,
      )
      .join("\n"),
  );
  preview.tabIndex = 0;
  content.append(preview);
  box.showModal();
}
export function links(
  term: Terminal,
  panel: Panel,
  root: Root,
  editor: Editor,
  valid: () => boolean,
  remember: () => void,
) {
  const alive = () => valid() && !!editor.project.rootFor(panel.ticket);
  const get = (c: Candidate): Link => ({ panel, path: c.path, line: c.line, column: c.column });
  const resolve = (c: Candidate) => request("locate", get(c), located);
  const open = async (c: Candidate) => {
    if (!alive()) throw "command.stale";
    const result = await resolve(c);
    if (!alive()) throw "command.stale";
    if (result.outside) return outside(get(c));
    const go = async (path: string) => {
      if (!alive()) throw "command.stale";
      remember();
      editor.explorer.shell.focus("editor");
      await editor.open({
        root,
        path,
        line: c.line,
        column: c.column,
        pin: true,
        focus: true,
        origin: "terminal",
      });
    };
    const [first] = result.paths;
    if (!first) throw "file.missing";
    if (result.paths.length === 1) return go(first);
    picker(
      "选择同名文件",
      result.paths.map((path) => ({ title: path, choose: () => go(path) })),
    );
  };
  let revision = 0;
  const provider = term.registerLinkProvider({
    provideLinks(row, done) {
      const seq = ++revision;
      const hits = candidates(hoveredLine(term, row));
      const hitsForRow: ILink[] = [];
      const run = async () => {
        for (const hit of hits) {
          if (!alive() || seq !== revision) break;
          const found = await resolve(hit).catch(() => null);
          if (!found || (!found.paths.length && !found.outside)) continue;
          hitsForRow.push({
            text: hit.text,
            range: hit.range,
            activate: (e) => {
              if (e.metaKey) act(() => open(hit));
              else status("按住 ⌘ 点击打开源码");
            },
          });
        }
        done(alive() && seq === revision ? hitsForRow : undefined);
      };
      void run().catch(() => done(undefined));
    },
  });
  const visible = () => {
    const items = new Map<string, Candidate>();
    const first = term.buffer.active.viewportY;
    for (let i = first; i < first + term.rows && items.size < 80; i++) {
      if (i > first && term.buffer.active.getLine(i)?.isWrapped) continue;
      for (const hit of candidates(hoveredLine(term, i + 1))) items.set(hit.text, hit);
    }
    if (!items.size) {
      status("当前可见终端区域没有可识别的文件位置");
      return;
    }
    picker(
      "从可见输出打开文件",
      [...items.values()].map((c) => ({ title: c.text, choose: () => open(c) })),
    );
  };
  return {
    visible,
    dispose: () => {
      revision++;
      provider.dispose();
    },
  };
}

export function agentLinks(agents: Agents) {
  const handlers = new WeakMap<Session, ReturnType<typeof links>>();
  let origin: Session | undefined;
  agents.onStart.add((s) => {
    handlers.set(
      s,
      links(
        s.view.term,
        s.panel,
        s.root,
        agents.editor,
        () => agents.sessions.includes(s),
        () => {
          origin = s;
        },
      ),
    );
  });
  agents.onClose.add((s) => {
    handlers.get(s)?.dispose();
    if (origin === s) origin = undefined;
  });
  agents.tools.add((s) => [
    control("从可见输出打开文件", () => handlers.get(s)?.visible(), "target", true),
  ]);
  agents.shell.add({
    id: "assistant.links",
    title: "从助手可见输出打开文件",
    group: "助手",
    key: "⌥⌘O",
    enabled: () => !!agents.active,
    run: () => agents.active && handlers.get(agents.active)?.visible(),
  });
  agents.context.focus = () => {
    const source = origin;
    origin = undefined;
    agents.focus(source ?? agents.active);
  };
}
