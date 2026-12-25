import { HighlightStyle, syntaxHighlighting } from "@codemirror/language";
import type { Extension } from "@codemirror/state";
import { tags } from "@lezer/highlight";
import type { Language } from "../detect.js";

const highlight = syntaxHighlighting(
  HighlightStyle.define([
    { tag: [tags.keyword, tags.operator], color: "var(--syntax-keyword)" },
    { tag: [tags.meta, tags.typeName, tags.tagName], color: "var(--syntax-type)" },
    { tag: [tags.string, tags.link], color: "var(--syntax-string)" },
    { tag: [tags.number, tags.atom, tags.bool, tags.null], color: "var(--syntax-number)" },
    {
      tag: [tags.attributeName, tags.propertyName, tags.function(tags.variableName)],
      color: "var(--syntax-property)",
    },
    { tag: tags.comment, color: "var(--dim)", fontStyle: "italic" },
    { tag: [tags.heading, tags.strong], fontWeight: "650", color: "var(--brand)" },
  ]),
);
const loaded = new Map<Language, Extension>();
export async function grammar(name: Language): Promise<Extension> {
  if (name === "plaintext") return [];
  const existing = loaded.get(name);
  if (existing) return existing;
  const file = ["markdown", "html", "xml", "vue", "svelte"].includes(name)
    ? await import("./markup.js")
    : await import("./code.js");
  const extension = [file.grammar(name), highlight];
  loaded.set(name, extension);
  return extension;
}
