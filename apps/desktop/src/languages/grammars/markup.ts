import { StreamLanguage } from "@codemirror/language";
import { detect, type Language, languages } from "../detect.js";
import { type State as Inner, parser } from "./code.js";

type Mode = {
  tag: boolean;
  comment: boolean;
  opening: "script" | "style" | null;
  language: Language;
  section: "script" | "style" | "{{" | "{" | "```" | "~~~" | null;
  inner: Inner;
};
const lexers = new Map<Language, ReturnType<typeof parser>>();
function nested(id: Language) {
  let lexer = lexers.get(id);
  if (!lexer) {
    lexer = parser(id);
    lexers.set(id, lexer);
  }
  return lexer;
}
function reset(state: Mode, section: Mode["section"], language: Language = "javascript") {
  state.section = section;
  state.language = language;
  state.inner = { until: "", literal: false, depth: 0 };
}
function embedded(label: string) {
  const name = label.toLowerCase();
  const match = languages.find((l) => l === name);
  return match ?? detect(`source.${name}`).language;
}
export function grammar(name: Language) {
  const md = name === "markdown";
  return StreamLanguage.define<Mode>({
    name,
    startState: () => ({
      tag: false,
      comment: false,
      opening: null,
      language: "javascript",
      section: null,
      inner: { until: "", literal: false, depth: 0 },
    }),
    // The line parser copies the inner scanner, so split views and an edit in
    // one embedded region do not trigger another full-document parser.
    copyState: (s) => ({ ...s, inner: { ...s.inner } }),
    token(s, state) {
      const section = state.section;
      if (md && s.sol()) {
        const marker = s.match(/^\s*(```|~~~)\s*([\w-]*)/);
        if (marker && typeof marker !== "boolean") {
          if (!section)
            reset(state, marker[1] === "~~~" ? "~~~" : "```", embedded(marker[2] ?? ""));
          else if (marker[1] === section) reset(state, null);
          s.skipToEnd();
          return "meta";
        }
      }
      if (section) {
        if (
          (section === "script" || section === "style") &&
          s.match(section === "script" ? /^<\/script\s*>/i : /^<\/style\s*>/i)
        ) {
          reset(state, null);
          return "tagName";
        }
        if (
          (section === "{" || section === "{{") &&
          !state.inner.depth &&
          !state.inner.until &&
          s.match(section === "{" ? "}" : "}}")
        ) {
          reset(state, null);
          return "bracket";
        }
        if (state.language === "plaintext") {
          s.skipToEnd();
          return "string";
        }
        return nested(state.language).token(s, state.inner);
      }
      if (md && s.sol() && s.match(/^#{1,6}\s/)) {
        s.skipToEnd();
        return "heading";
      }
      if (s.eatSpace()) return null;
      if (md && s.match(/^(?:`[^`]*`|\*\*[^*]+\*\*|__[^_]+__)/)) return "strong";
      if (md && s.match(/^\[[^\]]+\]\([^)]+\)/)) return "link";
      if (state.comment || s.match("<!--")) {
        state.comment = true;
        while (!s.eol()) {
          if (s.match("-->")) {
            state.comment = false;
            break;
          }
          s.next();
        }
        return "comment";
      }
      if (s.match(/^<\/?[\w:.-]+/)) {
        state.tag = true;
        const tag = s.current().toLowerCase();
        state.opening = tag === "<script" ? "script" : tag === "<style" ? "style" : null;
        return "tagName";
      }
      if (state.tag) {
        if (s.match(/^\/?>/)) {
          state.tag = false;
          if (state.opening && s.current() === ">")
            reset(state, state.opening, state.opening === "script" ? "typescript" : "css");
          state.opening = null;
          return "tagName";
        }
        if (s.match(/^(?:"[^"]*"|'[^']*')/)) return "string";
        if (s.match(/^[\w:@.-]+/)) return "attributeName";
      }
      if (name === "vue" && s.match("{{")) {
        reset(state, "{{", "typescript");
        return "bracket";
      }
      if (name === "svelte" && s.match("{")) {
        reset(state, "{", "typescript");
        return "bracket";
      }
      if (s.match(/^&[\w#]+;/)) return "atom";
      if (s.match(/^[^<\s`*[&>{]+/)) return null;
      s.next();
      return null;
    },
  });
}
