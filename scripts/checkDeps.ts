import { dirname, relative, resolve, sep } from "node:path";
import ts from "typescript";

// The template has one dependency-free browser package. Test and build tools run under Bun.
const root = resolve(import.meta.dirname, "../packages/eddie/src");
const sources = new Bun.Glob("**/*.{ts,tsx}");
for await (const name of sources.scan({ cwd: root })) {
  const path = resolve(root, name);
  const source = await Bun.file(path).text();
  for (const { fileName } of ts.preProcessFile(source, true, true).importedFiles) {
    const target = relative(root, resolve(dirname(path), fileName));
    if (!fileName.startsWith(".") || target === ".." || target.startsWith(`..${sep}`)) {
      throw new Error(`${name}: import outside the browser package: ${fileName}`);
    }
  }
}
