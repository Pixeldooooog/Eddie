import { mkdirSync, writeFileSync } from "node:fs";
import { gzipSync } from "node:zlib";

process.chdir(import.meta.dirname);
mkdirSync("dist", { recursive: true });
for (const name of ["reactTree", "solidTree", "compare"]) {
  const result = await Bun.build({
    entrypoints: [`src/${name}.ts`],
    target: "browser",
    minify: true,
    define: { "process.env.NODE_ENV": JSON.stringify("production") },
  });
  const file = result.outputs[0];
  if (!result.success || !file) throw new AggregateError(result.logs, "Comparison build failed");
  const data = await file.text();
  console.log(name, Buffer.byteLength(data), "B", gzipSync(data).length, "B gzip");
  if (name === "compare") {
    writeFileSync(
      "dist/index.html",
      `<!doctype html><html lang="zh-CN"><meta charset="utf-8">
    <title>Eddie · T111</title><style>
    body{margin:32px;font:14px system-ui;color:#174532}
    #result{white-space:pre-wrap;overflow-wrap:anywhere;line-height:1.65;max-width:800px}
    #host{width:360px}.window{height:640px;overflow:auto}.content{position:relative;height:200000px;}
    [aria-level="2"]{position:absolute;height:20px;line-height:20px;left:24px;right:0}
    [aria-selected=true]{background:#c2dfd3}
    </style><h1>目录树更新实验</h1><pre id="result"></pre><div id="host"></div>
    <script type="module">${data.replaceAll("</script", "<\\/script")}</script></html>`,
    );
  }
}
