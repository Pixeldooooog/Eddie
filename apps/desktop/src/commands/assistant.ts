import { type Focus, response, type Suggestion } from "../../../../contracts/otto/index.js";
import { element, node } from "../dom.js";
import type { Editor } from "../editor/index.js";
import { request } from "../ipc.js";
import { format, labels } from "../settings/protocol.js";
import { act, control, dialog, field, status } from "../shell/controls.js";
import type { Commands } from "./index.js";
import { picker } from "./palette.js";

export function assistant(editor: Editor, commands: Commands) {
  const { project, prefs, explorer } = editor;
  const { shell } = explorer;
  const item = (key: string) => prefs.data?.items.find((s) => s.key === key);
  const show = async (action: Suggestion) => {
    switch (action.id) {
      case "settings.open":
      case "settings.inspect": {
        if (!(await prefs.open(action.key))) return;
        const setting = item(action.key);
        if (!setting) return;
        const { effective, title } = setting;
        status(`已定位 ${title} · ${format(effective.value)}（${labels[effective.scope]}）`);
        return;
      }
      case "settings.search":
        return prefs.open(undefined, action.query);
      case "settings.preview":
        if (await prefs.change(action.key, action.scope, action.value))
          await prefs.open(action.key);
        return;
      case "layout.preview":
        return prefs.layout(action.position);
      case "commands.search":
        return commands.open(undefined, action.query);
      case "workspace.recent": {
        const recent = await commands.history();
        const matches = recent.filter((r) =>
          r.title.toLowerCase().includes(action.query.toLowerCase()),
        );
        return picker(
          matches.length ? "最近项目 · 名称匹配" : "名称未命中 · 全部最近项目",
          matches.length ? matches : recent,
        );
      }
      case "editor.reveal":
        if (editor.current) return explorer.locate(editor.current.target);
        throw "command.stale";
      case "language.inspect": {
        const tab = editor.current;
        if (
          !tab ||
          (action.language && action.language.toLowerCase() !== tab.language.toLowerCase())
        ) {
          status(`请先打开一个 ${action.language} 文件，再查看语言工具`);
          return;
        }
        return shell.run("language.tools");
      }
      case "services.inspect":
        return shell.run("resources.open");
    }
  };
  const open = () => {
    const focus: Focus = editor.view?.hasFocus
      ? "editor"
      : document.activeElement?.closest(".xterm")
        ? "terminal"
        : "other";
    const root = project.root,
      generation = project.generation,
      tab = editor.current;
    const { box, content } = dialog("查找设置与操作", "palette");
    const input = field("输入问题", "例如，为什么缩进是四格？");
    const note = node(
      "p",
      "muted",
      "先在本机查找。仅点「使用 Otto」时发送问题、焦点类型与公开命令目录，请勿输入隐私内容。",
    );
    note.role = "status";
    const bar = node("div", "hstack");
    const allow = node("input", "");
    allow.type = "checkbox";
    const label = node("label", "hstack");
    label.append(allow, "允许修改预览");
    let busy = false;
    const run = async (online: boolean) => {
      if (busy || !input.value.trim()) return;
      busy = true;
      input.disabled = true;
      allow.disabled = true;
      note.textContent = online ? "Otto 正在查找，关闭可取消…" : "正在本机查找…";
      const current = () =>
        generation === project.generation && root === project.root && tab === editor.current;
      try {
        const result = await request(
          "otto",
          {
            action: "ask",
            question: input.value.trim(),
            ticket: root?.ticket ?? null,
            generation,
            focus,
            document: !!tab,
            preview: allow.checked,
            online,
          },
          response,
        );
        if (!box.open) return;
        if (!current()) {
          box.close();
          return;
        }
        const choices = result.suggestions;
        if (!choices.length) {
          note.textContent = "没有可用建议";
          return;
        }
        busy = false;
        box.close();
        if (choices.length > 1) {
          picker(
            "选择目标",
            choices.map((a) => ({
              title: "key" in a ? (item(a.key)?.title ?? a.key) : a.id,
              choose: () => {
                if (!current()) throw "command.stale";
                return show(a);
              },
            })),
          );
        } else if (choices[0]) await show(choices[0]);
      } catch (error) {
        if (!box.open) throw error;
        note.textContent =
          error === "workspace.untrusted"
            ? "请在可信项目目录中预览本项目设置。"
            : online
              ? "Otto 不可用或建议被拒绝。检查发布包、Bun 和独立模型配置，或使用本机查找。"
              : "无法定位，请改用设置键、命令名，或先打开文件。";
      } finally {
        busy = false;
        input.disabled = false;
        allow.disabled = false;
        if (box.open) input.focus();
      }
    };
    bar.append(
      label,
      control("使用 Otto", () => run(true)),
      control("本机查找", () => run(false), undefined, false, "primary"),
    );
    input.maxLength = 240;
    input.onkeydown = (e) => {
      if (!e.isComposing && e.key === "Enter") {
        e.preventDefault();
        act(() => run(false));
      }
    };
    const cancel = () => box.close();
    project.onCancel.add(cancel);
    box.addEventListener(
      "close",
      () => {
        project.onCancel.delete(cancel);
        if (busy) act(() => request("otto", { action: "cancel" }, response));
      },
      { once: true },
    );
    content.append(input, note, bar);
    box.showModal();
    input.focus();
  };
  shell.add({
    id: "otto.open",
    title: "Otto · 查找设置与操作",
    keywords: "自然语言 帮助",
    group: "设置",
    key: "⌥⌘P",
    run: open,
  });
  const button = control("Otto", open);
  button.onmousedown = (e) => e.preventDefault();
  element("layout-tools").prepend(button);
}
