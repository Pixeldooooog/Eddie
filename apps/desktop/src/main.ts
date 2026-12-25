import { Changes } from "./changes/index.js";
import { Commands } from "./commands/index.js";
import { Context } from "./context/index.js";
import { commands as editorCommands } from "./editor/commands/index.js";
import { Editor } from "./editor/index.js";
import { saving } from "./editor/save.js";
import { FileActions } from "./explorer/actions.js";
import { Explorer } from "./explorer/index.js";
import { GitState } from "./git/status.js";
import { current } from "./ipc.js";
import { largeFiles } from "./largeFile/index.js";
import { Agents } from "./panels/index.js";
import { recovery } from "./recovery/index.js";
import { Search } from "./search/index.js";
import { Preferences } from "./settings/index.js";
import { report } from "./shell/controls.js";
import { Shell } from "./shell/index.js";
import { Sections } from "./shell/sections.js";
import { agentLinks } from "./terminal/links.js";
import { Project } from "./workspace.js";

document.addEventListener("click", (e) => {
  if (e.target instanceof Element && e.target.closest("a")) e.preventDefault();
});
async function start() {
  const shell = new Shell();
  const project = new Project(await current());
  const prefs = new Preferences(project);
  const commands = new Commands(shell, project, prefs);
  await Promise.all([prefs.refresh().catch(report), commands.init().catch(report)]);
  const sidebar = new Sections(shell, "left");
  const explorer = new Explorer(project, shell, sidebar, prefs);
  const actions = new FileActions(explorer);
  const search = new Search(explorer, actions);
  const editor = new Editor(explorer, prefs, actions, search);
  editorCommands(editor);
  saving(editor);
  largeFiles(editor);
  recovery(editor);
  const context = new Context(editor, actions);
  const bottom = new Sections(shell, "bottom");
  const agents = new Agents(editor, context, bottom);
  agentLinks(agents);
  const git = new GitState(editor);
  const changes = new Changes(agents, sidebar);
  changes.batches.changed.add(() => git.refresh());
  shell.focus("editor");
}
start().catch(report);
