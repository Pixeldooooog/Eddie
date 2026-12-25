import { readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";

const root = resolve(import.meta.dirname, "../../../apps/desktop");
const result = await Bun.build({
  entrypoints: [resolve(import.meta.dirname, "page.ts")],
  minify: true,
  target: "browser",
});
if (!result.success || !result.outputs[0]) throw new AggregateError(result.logs);
const html = readFileSync(resolve(root, "index.html"), "utf8");
const source = await result.outputs[0].text();
writeFileSync(
  resolve(import.meta.dirname, "layout.html"),
  html
    .replace("<head>", "<head><base href='../../../apps/desktop/dist/'/>")
    .replace(
      '<script type="module" src="main.js"></script>',
      () => `<script type="module">${source}</script>`,
    ),
);
