import { copyFileSync, mkdirSync, writeFileSync } from "node:fs";

process.chdir(import.meta.dirname);
mkdirSync("dist", { recursive: true });
const result = await Bun.build({
  entrypoints: ["ui/probe.ts", "../../apps/desktop/src/trial.ts"],
  naming: "[name].[ext]",
  minify: true,
  outdir: "dist",
  target: "browser",
});
if (!result.success) throw new AggregateError(result.logs, "Terminal build failed");
writeFileSync(
  "dist/icon.png",
  Buffer.from(
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGMQ0TD/DwACOgFzk34YtwAAAABJRU5ErkJggg==",
    "base64",
  ),
);
copyFileSync("node_modules/@xterm/xterm/css/xterm.css", "dist/xterm.css");
copyFileSync("ui/index.html", "dist/index.html");
copyFileSync("ui/probe.css", "dist/probe.css");
for (const file of ["trial.html", "trial.css", "reader.css", "sidebar.css"]) {
  copyFileSync(`../../apps/desktop/${file}`, `dist/${file}`);
}
