import { copyFileSync, readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";

const app = resolve(import.meta.dir, "../../apps/desktop");
const out = resolve(app, "dist");
const build = await Bun.build({
  entrypoints: [resolve(app, "src/main.ts")],
  minify: true,
  splitting: true,
  target: "browser",
  outdir: out,
  plugins: [
    {
      name: "sample",
      setup(api) {
        api.onLoad({ filter: /\/(terminal|editor)\/index\.ts$/ }, ({ path }) => {
          const source = readFileSync(path, "utf8");
          const contents = source
            .replace(
              "for (const fn of this.onCommit)",
              'window.dispatchEvent(new Event("eddie-commit")); for (const fn of this.onCommit)',
            )
            .replace(
              "await new Promise<void>((done) => this.term.write(new Uint8Array(chunk.data), done));",
              'const start=performance.now(); $& window.dispatchEvent(new CustomEvent("eddie-term",{detail:{size:chunk.data.length,start}}));',
            );
          if (source === contents) throw Error("Measurement hook missing");
          return { contents, loader: "ts" };
        });
      },
    },
  ],
});
if (!build.success) throw new AggregateError(build.logs);
copyFileSync(resolve(import.meta.dir, "render.mjs"), resolve(out, "render.mjs"));
writeFileSync(
  resolve(out, "index.html"),
  readFileSync(resolve(app, "index.html"), "utf8").replace(
    '<script type="module"',
    '<script type="module" src="render.mjs"></script><script type="module"',
  ),
);
