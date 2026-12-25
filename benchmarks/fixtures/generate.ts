import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { makeConflictProjects, makeReplay } from "./projects.js";

export const scenarios = ["S0", "S1", "S2", "S3", "S4", "S5", "S6", "S7"] as const;
export type Scenario = (typeof scenarios)[number];
export const seed = 20261224;
export const version = "eddie-s1-20261224";

const languages = [
  ["ts", "export function orderID() { return 1; }", "//"],
  ["go", "package orders\nfunc ID() int { return 1 }", "//"],
  ["py", "def order_id():\n    return 1", "#"],
  ["rs", "pub fn order_id() -> usize { 1 }", "//"],
  ["java", "class Order { int id() { return 1; } }", "//"],
  ["swift", "func orderID() -> Int { 1 }", "//"],
  ["cs", "class Order { public int Id => 1; }", "//"],
  ["sql", "SELECT 1 AS order_id;", "--"],
  ["html", "<p>订单</p>", "<!--", " -->"],
  ["md", "# 订单", "-", ""],
] as const;

function padded(prefix: string, bytes: number, open: string, end = "") {
  const room = bytes - Buffer.byteLength(prefix) - open.length - end.length - 1;
  if (room < 0) throw new Error("Source exceeds the fixture's byte budget");
  const row = `${open} 测试订单 / deterministic content / ${seed} / reading and scrolling${end}\n`;
  const length = Buffer.byteLength(row);
  return `${prefix + row.repeat(Math.floor(room / length)) + open + " ".repeat(room % length) + end}\n`;
}

function mixed(root: string) {
  for (let i = 0; i < 10_000; i++) {
    const dir = join(
      root,
      `g${Math.floor(i / 1000)}/p${Math.floor(i / 100) % 10}/src/domain/order/cases`,
    );
    if (i % 100 === 0) mkdirSync(dir, { recursive: true });
    const lang = languages[i % languages.length];
    if (!lang) throw new Error("Unknown language");
    const [ext, code, open, end = ""] = lang;
    const id = String(i).padStart(5, "0");
    const marker = i % 400 === 17 ? " EDDIE_NEEDLE" : "";
    const prefix = `${code}\n${open} item-${id}${marker}${end}\n`;
    writeFileSync(
      join(dir, `item-${id}.${ext}`),
      padded(prefix, i < 7600 ? 10_486 : 10_485, open, end),
    );
  }
}

function largeTree(root: string) {
  writeFileSync(join(root, ".gitignore"), "ignored/\n");
  for (const [name, count, stride] of [
    ["wide", 10_000, 1000],
    ["repos", 88_998, 1000],
    ["ignored", 999, 333],
  ] as const) {
    for (let i = 0; i < count; i++) {
      const dir =
        name === "repos"
          ? join(
              root,
              `repos/g${Math.floor(i / 1000)}/p${Math.floor(i / 100) % 10}/src/main/backend/internal/orders/v1/data/unit/cases`,
            )
          : join(root, name);
      if (i % 100 === 0) mkdirSync(dir, { recursive: true });
      const id = String(i).padStart(5, "0");
      const prefix = `export const order = ${i}; // ${name}${i % stride === 0 ? " EDDIE_NEEDLE" : ""}\n`;
      writeFileSync(join(dir, `order-${id}.ts`), padded(prefix, 256, "//"));
    }
  }
  for (const prefix of ["api", "archive"]) {
    const dir = join(root, prefix, "orders");
    mkdirSync(dir, { recursive: true });
    writeFileSync(
      join(dir, "service.go"),
      padded(`package orders\n// ${prefix} EDDIE_NEEDLE\n`, 256, "//"),
    );
  }
}

function bigFiles(root: string) {
  const block = Buffer.alloc(128 * 1024, 32);
  const log = join(root, "events.log");
  for (let page = 0; page < 800; page++) {
    for (let i = 0; i < 1024; i++) {
      const row = String(page * 1024 + i + 1).padStart(6, "0");
      block.write(`event=${row} seed=${seed} action=order-created`, i * 128);
      block[i * 128 + 127] = 10;
    }
    writeFileSync(log, block, { flag: "a" });
  }
  const prefix = '{"line":"';
  const end = 'EDDIE_JSON_END"}';
  writeFileSync(
    join(root, "long.json"),
    prefix + "x".repeat(20 * 1024 ** 2 - prefix.length - end.length) + end,
  );
  writeFileSync(
    join(root, "all-bytes.bin"),
    Uint8Array.from({ length: 256 }, (_, index) => index),
  );
  writeFileSync(join(root, "invalid.txt"), Uint8Array.of(97, 195, 40, 255, 98, 10));
}

export function generate(base: string, scenario: Scenario) {
  const root = join(base, scenario);
  // Never reset, merge into or delete an existing sample.
  mkdirSync(root, { mode: 0o700 });
  switch (scenario) {
    case "S0":
      return;
    case "S1": {
      const prefix =
        'package main\n// EDDIE_FIRST_SCREEN\nfunc main() {\n\tprintln("订单已创建")\n}\n';
      return writeFileSync(join(root, "main.go"), padded(prefix, 1024 ** 2, "//"));
    }
    case "S2":
      return mixed(root);
    case "S3":
      return largeTree(root);
    case "S4":
      return bigFiles(root);
    case "S5":
      return writeFileSync(
        join(root, "scenario.json"),
        `${JSON.stringify(
          {
            project: "../S2",
            tabs: [0, 1, 2, 3, 4],
            languageServices: 1,
            panels: ["streaming", "idle"],
          },
          null,
          2,
        )}\n`,
      );
    case "S6":
      return makeReplay(root);
    case "S7":
      return makeConflictProjects(root);
  }
}
