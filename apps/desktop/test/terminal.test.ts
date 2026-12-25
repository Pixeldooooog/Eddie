import { expect, test } from "bun:test";
import { Terminal } from "@xterm/xterm";
import { paste } from "../../../tests/live/ui/input.js";
import { terminalLinks } from "../src/links.js";
import { handler } from "../src/sample.js";

test("T114 AG-2 / AG-3 xterm resolves the same line from either wrapped row and never submits", async () => {
  const term = new Terminal({ cols: 20, rows: 8, logLevel: "off" });
  const output: string[] = [];
  term.onData((data) => output.push(data));
  const write = (data: string) => new Promise<void>((done) => term.write(data, done));
  try {
    const files = { [handler]: "sample", "资料/带 空格.ts": "sample" };
    const resolve = (row: number) => terminalLinks(term, row, files, "/tmp/S7/shop");
    await write("中文 \x1b[32mapi/orders/handler.go:52\x1b[0m\r\n资料/带 空格.ts:1\r\n");
    expect(resolve(1)).toEqual(resolve(2));
    expect(resolve(1)[0]).toEqual({
      paths: [handler],
      line: 52,
      column: 1,
      text: `${handler}:52`,
      range: { start: { x: 6, y: 1 }, end: { x: 9, y: 2 } },
    });
    expect(resolve(3)[0]?.paths).toEqual(["资料/带 空格.ts"]);
    expect(resolve(4)).toEqual([]);
    const text = "第一行\n第二行";
    expect(() => paste(text, term.modes.bracketedPasteMode)).toThrow("paste.mode");
    await write("\x1b[?2004h");
    expect(paste(text, term.modes.bracketedPasteMode)).toEqual({
      text,
      type: "paste",
      bracketed: true,
    });
    await write("\x1b[?2004l");
    expect(() => paste(text, term.modes.bracketedPasteMode)).toThrow("paste.mode");
    expect(output).toEqual([]);
  } finally {
    term.dispose();
  }
});
