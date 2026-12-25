import type { Terminal } from "@xterm/xterm";
import type { Files } from "./sample.js";

export type Cell = { text: string; x: number; y: number; width: number };
export type Location = { paths: string[]; line: number; column: number };
type Point = { x: number; y: number };
type Hit = Location & { text: string; range: { start: Point; end: Point } };

function available(files: Files) {
  return Object.keys(files).filter((path) => typeof files[path] === "string");
}

export function locate(text: string, files: Files, root: string) {
  const names = available(files);
  const exact = text.startsWith(`${root}/`)
    ? text.slice(root.length + 1)
    : text.startsWith("./")
      ? text.slice(2)
      : text;
  if (exact !== text || exact.includes("/")) return names.filter((name) => name === exact);
  return names.filter((path) => path.split("/").at(-1) === text);
}

const escapePattern = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
function pattern(files: Files, root: string) {
  const names = available(files);
  const candidates = new Set<string>();
  for (const name of names) {
    candidates.add(name);
    candidates.add(`./${name}`);
    candidates.add(`${root}/${name}`);
    candidates.add(name.split("/").at(-1) ?? name);
  }
  const anyName = Array.from(candidates, escapePattern)
    .sort((a, b) => b.length - a.length)
    .join("|");
  const left = "(?:^|[\\s(\\[{\"'`*，。（【「“‘])";
  const right = "(?=$|[\\s)\\]}\"'`*,;，。；）】」”’]|\\.(?=\\s|$))";
  return new RegExp(
    `${left}((${anyName})(?::([1-9][0-9]{0,7})(?:([:-])([1-9][0-9]{0,7}))?)?)${right}`,
    "gu",
  );
}

// Only inspect the short, hovered, visually wrapped line. No transcript, history or URL parsing.
export function linkSpans(cells: Cell[], files: Files, root: string): Hit[] {
  if (!cells.length || !available(files).length) return [];
  const spans: Hit[] = [];
  let text = "";
  const positions: Cell[] = [];
  for (const cell of cells) {
    const value = cell.text || " ";
    if (text.length + value.length > 4096) return [];
    text += value;
    for (let i = 0; i < value.length; i++) positions.push(cell);
  }
  for (const match of text.matchAll(pattern(files, root))) {
    const [whole, link, name, n, separator, m] = match;
    if (!link || !name) continue;
    const line = Number(n ?? 1);
    if (separator === "-" && Number(m) < line) continue;
    const column = separator === ":" ? Number(m) : 1;
    const endOffset = match.index + whole.length;
    const first = positions[endOffset - link.length],
      last = positions[endOffset - 1];
    if (!first || !last) continue;
    const paths = locate(name, files, root);
    if (!paths.length) continue;
    spans.push({
      text: link,
      paths,
      line,
      column,
      range: { start: { x: first.x, y: first.y }, end: { x: last.x + last.width - 1, y: last.y } },
    });
  }
  return spans;
}

export function hoveredLine(term: Terminal, row: number) {
  const buffer = term.buffer.active;
  let first = row - 1,
    last = first;
  while (first > 0 && buffer.getLine(first)?.isWrapped) {
    if (last - first >= 7) return [];
    first--;
  }
  while (buffer.getLine(last + 1)?.isWrapped) {
    if (last - first >= 7) return [];
    last++;
  }
  const cells: Cell[] = [];
  for (let i = first; i <= last; i++) {
    const line = buffer.getLine(i);
    if (!line) return [];
    for (let x = 0; x < Math.min(line.length, term.cols); x++) {
      const cell = line.getCell(x);
      if (!cell?.getWidth()) continue;
      cells.push({ text: cell.getChars(), width: cell.getWidth(), x: x + 1, y: i + 1 });
    }
  }
  return cells;
}

export function terminalLinks(term: Terminal, row: number, files: Files, root: string) {
  return linkSpans(hoveredLine(term, row), files, root);
}

export function linkSource(
  term: Terminal,
  files: () => Files,
  root: string,
  open: (location: Location) => void,
  hint: () => void,
) {
  // Use the visible text, never an embedded OSC URL.
  term.parser.registerOscHandler(8, () => true);
  term.registerLinkProvider({
    provideLinks(row, done) {
      const hits = terminalLinks(term, row, files(), root);
      done(
        hits.map(({ text, range, paths, line, column }) => ({
          range,
          text,
          activate(event: MouseEvent) {
            if (event.metaKey) open({ paths, line, column });
            else hint();
          },
        })),
      );
    },
  });
}
