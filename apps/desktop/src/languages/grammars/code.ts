import { StreamLanguage, type StringStream } from "@codemirror/language";
import type { Language } from "../detect.js";

const words = new Set(
  `abstract async await as assert break by case catch chan class const continue data def defer del do else enum except export extends extern false final finally fn for foreach from func function fun go goto if impl implements import in include instanceof interface internal is lambda let map match mod module mut namespace new nil nonlocal not null of operator or override package pass private protected protocol pub public raise range readonly ref return sealed self static struct super switch synchronized this throw throws trait true try type typeof undefined union unsafe use using val var virtual void when where while with yield record requires default guard init extension inout static macro_rules then end local until echo fi done elif esac elif unless require puts rescue and else global nonlocal typealias alias move crate dyn select go interface constructor out open lazy suspend export macro const volatile typedef sizeof signed unsigned template typename constexpr auto inline __attribute__ @interface @implementation @end`.split(
    " ",
  ),
);
const sql = new Set(
  `select from where and or when join inner left right update set not table alter delete drop on order by group limit null as is into insert values having asc desc create index view procedure database begin end distinct like then else case union all sum avg count with outer exists in primary key constraint references returning cascade`.split(
    " ",
  ),
);
const types = new Set(
  `int int8 int16 int32 int64 uint uint32 uint64 string str String i32 i64 i8 i16 u8 u16 u32 u64 bool byte char double float float32 float64 f32 f64 number boolean unknown never any object long short error usize void rune`.split(
    " ",
  ),
);
export interface State {
  until: string;
  literal: boolean;
  depth: number;
}
function rest(stream: StringStream, state: State) {
  let escaped = false;
  while (!stream.eol()) {
    if (!escaped && stream.match(state.until)) {
      state.until = "";
      break;
    }
    const c = stream.next();
    escaped = state.literal && c === "\\" && !escaped;
  }
  if (state.until.length === 1 && state.until !== "`") state.until = "";
  return state.literal ? "string" : "comment";
}
export function parser(name: Language): import("@codemirror/language").StreamParser<State> {
  const python = name === "python";
  const hash = [
    "python",
    "ruby",
    "shellscript",
    "yaml",
    "toml",
    "ini",
    "makefile",
    "dockerfile",
    "r",
    "perl",
    "elixir",
    "graphql",
    "powershell",
    "terraform",
    "cmake",
  ].includes(name);
  const dash = ["sql", "lua", "haskell"].includes(name);
  const line = hash ? "#" : dash ? "--" : "//";
  return {
    name,
    startState: () => ({ until: "", literal: false, depth: 0 }),
    languageData: { commentTokens: { line }, indentOnInput: /^\s*[}\])]\s*$/ },
    indent: (state, next, ctx) =>
      python ? null : Math.max(0, state.depth - Number(/^[}\])]/.test(next))) * ctx.unit,
    token(stream, state) {
      if (state.until) return rest(stream, state);
      if (stream.eatSpace()) return null;
      if (stream.match(name === "clojure" ? ";" : line) || (name === "ini" && stream.match(";"))) {
        stream.skipToEnd();
        return "comment";
      }
      if (!hash && !dash && stream.match("/*")) {
        state.until = "*/";
        state.literal = false;
        return rest(stream, state);
      }
      if (name === "css" && stream.match(/^(?:[.#:-][\w-]+|[\w-]+(?=\s*:))/)) return "propertyName";
      if (name === "json" && stream.match(/^"(?:[^"\\]|\\.)*"(?=\s*:)/)) return "propertyName";
      if (
        name === "yaml" &&
        stream.match(/^[\w.\p{L}-]+(?:[ \t]+[\w.\p{L}-]+)*[ \t]*(?=:(?:\s|$))/u)
      )
        return "propertyName";
      if ((name === "ini" || name === "toml") && stream.sol() && stream.match(/^\[+[^\]]+\]+/))
        return "heading";
      if (stream.match(/^(?:\d+(?:\.\d*)?(?:[eE][-+]?\d+)?|0x[\da-f]+)/i)) return "number";
      if (stream.match(/^(?:"""|'''|["'`])/)) {
        state.until = stream.current();
        state.literal = true;
        return rest(stream, state);
      }
      if (stream.match(/^[@#][\w.]+/)) return "meta";
      if (stream.match(/^[\p{L}_$][\p{L}\p{N}_$]*/u)) {
        const id = stream.current();
        if (name === "sql" && sql.has(id.toLowerCase())) return "keyword";
        if (name === "dockerfile" && /^[A-Z]+$/.test(id)) return "keyword";
        if (["true", "false", "null", "nil", "None", "True", "False", "undefined"].includes(id))
          return "atom";
        if (words.has(id)) return "keyword";
        if (stream.match(/^\s*:/, false)) return "propertyName";
        if (types.has(id) || /^[A-Z]/.test(id)) return "typeName";
        if (stream.match(/^\s*\(/, false)) return "variableName.function";
        return "variableName";
      }
      const c = stream.next() ?? "";
      if ("({[".includes(c)) {
        state.depth++;
        return "bracket";
      }
      if (")}]".includes(c)) {
        state.depth = Math.max(0, state.depth - 1);
        return "bracket";
      }
      if ("+-*=!&%<>|?".includes(c)) return "operator";
      return null;
    },
  };
}
export function grammar(name: Language) {
  return StreamLanguage.define<State>(parser(name));
}
