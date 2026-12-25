import { packs } from "../../../../contracts/languages/index.js";
export const languages = [
  "typescript",
  "typescriptreact",
  "javascript",
  "javascriptreact",
  "go",
  "java",
  "python",
  "rust",
  "swift",
  "c",
  "cpp",
  "objectivec",
  "csharp",
  "kotlin",
  "html",
  "css",
  "vue",
  "svelte",
  "json",
  "yaml",
  "toml",
  "xml",
  "markdown",
  "sql",
  "shellscript",
  "dockerfile",
  "plaintext",
  "ruby",
  "php",
  "lua",
  "scala",
  "dart",
  "zig",
  "r",
  "perl",
  "elixir",
  "haskell",
  "proto",
  "graphql",
  "ini",
  "makefile",
  "clojure",
  "cmake",
  "groovy",
  "powershell",
  "terraform",
] as const;
export type Language = (typeof languages)[number];
export const labels = Object.fromEntries(packs.map((p) => [p.id, p.label])) as Record<
  Language,
  string
>;
const exact = new Map<string, Language>(),
  extensions: Record<string, Language> = Object.create(null);
for (const id of languages) {
  const pack = packs.find((row) => row.id === id);
  if (!pack) throw Error("Missing language definition");
  for (const name of pack.filenames) exact.set(name, id);
  for (const suffix of pack.extensions) extensions[suffix] = id;
}
export function detect(path: string, first = "", override?: Language) {
  if (override) return { language: override, source: "手动" };
  const name = path.split("/").at(-1)?.toLowerCase() ?? "";
  const known = exact.get(name) ?? (name.startsWith("dockerfile.") ? "dockerfile" : null);
  if (known) return { language: known, source: "文件名" };
  const suffix = name.split(".").at(-1) ?? "";
  if (name.includes(".") && Object.hasOwn(extensions, suffix)) {
    const language = extensions[suffix];
    if (language) return { language, source: "扩展名" };
  }
  if (first.startsWith("#!")) {
    for (const [pattern, language] of [
      [/python/, "python"],
      [/ruby/, "ruby"],
      [/node|bun|deno/, "javascript"],
      [/bash|zsh|sh\b/, "shellscript"],
      [/perl/, "perl"],
    ] as const) {
      if (pattern.test(first.slice(0, 200))) return { language, source: "首行" };
    }
  }
  return { language: "plaintext" as const, source: "默认" };
}
