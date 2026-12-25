import { copyFileSync, mkdirSync, writeFileSync } from "node:fs";

process.chdir(import.meta.dirname);
mkdirSync("dist", { recursive: true });
// Tauri needs RGBA even for a local, unbundled executable. A single solid pixel suffices.
writeFileSync(
  "dist/icon.png",
  Buffer.from(
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGMQ0TD/DwACOgFzk34YtwAAAABJRU5ErkJggg==",
    "base64",
  ),
);
const result = await Bun.build({
  entrypoints: ["ui/probe.ts"],
  minify: true,
  outdir: "dist",
  target: "browser",
});
if (!result.success) throw new AggregateError(result.logs, "Build failed");
for (const name of ["index.html", "probe.css"]) copyFileSync(`ui/${name}`, `dist/${name}`);
