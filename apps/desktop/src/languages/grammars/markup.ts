import { StreamLanguage } from "@codemirror/language";
import type { Language } from "../detect.js";
export function grammar(name: Language) {
  const md = name === "markdown";
  return StreamLanguage.define<{ tag: boolean; comment: boolean; block: boolean }>({
    name,
    startState: () => ({ tag: false, comment: false, block: false }),
    token(s, state) {
      if (md && s.sol() && s.match(/^(?:```|~~~)/)) {
        state.block = !state.block;
        s.skipToEnd();
        return "meta";
      }
      if (state.block) {
        s.skipToEnd();
        return "string";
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
        return "tagName";
      }
      if (state.tag) {
        if (s.match(/^\/?>/)) {
          state.tag = false;
          return "tagName";
        }
        if (s.match(/^(?:"[^"]*"|'[^']*')/)) return "string";
        if (s.match(/^[\w:@.-]+/)) return "attributeName";
      }
      if (s.match(/^&[\w#]+;/)) return "atom";
      if (s.match(/^[^<\s`*[&>]+/)) return null;
      s.next();
      return null;
    },
  });
}
