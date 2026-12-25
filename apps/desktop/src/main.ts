import { describe } from "../../../contracts/commands/index.js";
import { element } from "./dom.js";
import { current } from "./ipc.js";

const app = element("app");
document.addEventListener("click", (e) => {
  if (e.target instanceof Element && e.target.closest("a")) e.preventDefault();
});
current()
  .then((w) => {
    app.textContent = w.roots.length ? "Eddie" : "Eddie · 打开文件或目录";
  })
  .catch((err) => {
    app.textContent = describe(err);
  });
