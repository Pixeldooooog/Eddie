import { dirname, relative, resolve, sep } from "node:path";
import ts from "typescript";

const repo = resolve(import.meta.dirname, "..");
const sources = new Bun.Glob("**/*.{ts,tsx}");

async function check(directory: string, imports: readonly string[] = []) {
  const root = resolve(repo, directory);
  for await (const name of sources.scan({ cwd: root })) {
    const path = resolve(root, name);
    const source = await Bun.file(path).text();
    for (const { fileName } of ts.preProcessFile(source, true, true).importedFiles) {
      const target = relative(root, resolve(dirname(path), fileName));
      if (fileName.startsWith(".") && target !== ".." && !target.startsWith(`..${sep}`)) continue;
      const dependency = fileName.startsWith(".")
        ? relative(repo, resolve(dirname(path), fileName))
        : fileName;
      if (!imports.includes(dependency)) {
        throw new Error(`${directory}/${name}: import outside the browser package: ${fileName}`);
      }
    }
  }
}

// The template stays dependency-free. The S7 trial reuses only the terminal UI.
await check("packages/eddie/src");
await check("apps/desktop/src", [
  "contracts/commands/index.js",
  "contracts/workspace/index.js",
  "contracts/languages/index.js",
  "contracts/tools/index.js",
  "contracts/otto/index.js",
  "contracts/diagnostics/index.js",
  "contracts/changes/index.js",
  "contracts/panels/index.js",
  "contracts/documents/index.js",
  "contracts/files/index.js",
  "@codemirror/commands",
  "@codemirror/language",
  "@lezer/highlight",
  "@codemirror/state",
  "@codemirror/view",
  "@tauri-apps/api/core",
  "@xterm/xterm",
  "@xterm/addon-fit",
  "tests/live/ui/terminal.js",
]);
await check("tests/live/ui", ["@tauri-apps/api/core", "@xterm/addon-fit", "@xterm/xterm"]);
