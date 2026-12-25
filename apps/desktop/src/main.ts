import { element } from "./dom.js";
import { current } from "./ipc.js";
import { report } from "./shell/controls.js";
import { Shell } from "./shell/index.js";

document.addEventListener("click", (e) => {
  if (e.target instanceof Element && e.target.closest("a")) e.preventDefault();
});
const shell = new Shell();
current()
  .then((workspace) => {
    document.title = workspace.roots[0]?.name ?? "Eddie";
    shell.focus("editor");
  })
  .catch(report);
element("notice").textContent = "Eddie";
