import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { lstatSync, readdirSync, readFileSync, readlinkSync } from "node:fs";
import { basename, extname, join } from "node:path";
import expected from "./expected.json" with { type: "json" };
import type { Scenario } from "./generate.js";
import { git } from "./projects.js";

const expectedLinks = {
  "shop/links/handler.go": "../api/orders/handler.go",
  "shop/links/loop": "..",
  "shop/links/external": "../../other/api/orders/handler.go",
  "shop/links/missing": "../absent.go",
};

function verifyLog(bytes: Buffer) {
  assert.equal(bytes.length, 104_857_600);
  for (let offset = 0; offset < bytes.length; offset += 128) {
    assert.equal(bytes[offset + 127], 10);
    assert.equal(
      bytes.toString("ascii", offset, offset + 12),
      `event=${String(offset / 128 + 1).padStart(6, "0")}`,
    );
  }
}

function verifyLargeFile(name: string, bytes: Buffer) {
  switch (name) {
    case "events.log":
      return verifyLog(bytes);
    case "long.json": {
      assert.equal(bytes.length, 20_971_520);
      assert(!bytes.includes(10) && !bytes.includes(13));
      const parsed: unknown = JSON.parse(bytes.toString());
      assert(parsed && typeof parsed === "object" && "line" in parsed);
      assert(typeof parsed.line === "string" && parsed.line.endsWith("EDDIE_JSON_END"));
      return;
    }
    case "all-bytes.bin":
      return assert(bytes.equals(Buffer.from(Array.from({ length: 256 }, (_, n) => n))));
    case "invalid.txt": {
      assert.equal(bytes.toString("hex"), "61c328ff620a");
      assert.throws(() => new TextDecoder("utf-8", { fatal: true }).decode(bytes));
      return;
    }
    default:
      throw new Error(`Unexpected S4 path ${name}`);
  }
}

function verifyReplay(root: string) {
  for (const project of ["alpha", "beta", "gamma"]) {
    const repo = join(root, project);
    const stream = readFileSync(join(root, `${project}.log`));
    assert.equal(stream.length, 10_485_760);
    const targets = Array.from(stream.toString().matchAll(/src\/item-\d{3}\.ts:2\b/g), (m) => m[0]);
    assert.equal(targets.length, 200);
    assert.equal(new Set(targets).size, 200);
    for (const ref of targets) {
      const content = readFileSync(join(repo, ref.slice(0, -2)), "utf8");
      assert(content.startsWith(`// ${project}\nexport const order = `));
    }
    const diff = git(repo, "diff", "--no-ext-diff", "--no-textconv", "--unified=0");
    assert.equal(diff.match(/^@@ /gm)?.length, 50);
    assert.equal(diff.match(/^diff --git /gm)?.length, 50);
  }
}

function verifyGit(root: string) {
  const shop = join(root, "shop");
  const status = git(shop, "status", "--porcelain=v1", "--untracked-files=all");
  assert.equal(status, "MM api/orders/service.go\n?? untracked.md\n");
  const service = "api/orders/service.go";
  const head = git(shop, "show", `HEAD:${service}`);
  const index = git(shop, "show", `:${service}`);
  const disk = readFileSync(join(shop, service), "utf8");
  assert(head.includes("Region = 0") && head.includes("Retries = 0"));
  assert.equal(index, head.replace("Region = 0", "Region = 1"));
  assert.equal(disk, index.replace("Retries = 0", "Retries = 2"));
  const path = "api/orders/handler.go";
  const lines = readFileSync(join(shop, path), "utf8").split("\n");
  assert(lines[41]?.startsWith("func submit("));
  assert(lines[51]?.includes("shop 基线订单🍎"));
  assert.equal(lines[60], "}");
  assert(readFileSync(join(root, "other", path), "utf8").includes("other 基线订单🍎"));
  assert.equal(git(join(root, "other"), "status", "--porcelain=v1"), "");
  assert(readFileSync(join(shop, "资料/带 空格.ts"), "utf8").endsWith('e\u0301";\r\n'));
  assert.equal(readFileSync(join(shop, ".env.example"), "utf8"), "API_KEY=FAKE_EDDIE_TEST_ONLY\n");
}

function assertInput(root: string, id: Scenario, files: number, bytes: number, depth: number) {
  switch (id) {
    case "S0":
      assert.deepEqual([files, bytes, depth], [0, 0, 0]);
      break;
    case "S1": {
      assert.deepEqual([files, bytes, depth], [1, 1_048_576, 0]);
      const source = readFileSync(join(root, "main.go"), "utf8");
      assert.equal(source.split("EDDIE_FIRST_SCREEN").length, 2);
      assert(
        source
          .slice(0, 120)
          .includes('EDDIE_FIRST_SCREEN\nfunc main() {\n\tprintln("订单已创建")\n}'),
      );
      break;
    }
    case "S2":
      assert.deepEqual([files, bytes, depth], [10000, 104857600, 6]);
      break;
    case "S3": {
      assert.deepEqual([files, bytes, depth], [100000, 25599753, 12]);
      assert.equal(readdirSync(join(root, "wide")).length, 10000);
      assert.equal(readdirSync(join(root, "ignored")).length, 999);
      assert.equal(readFileSync(join(root, ".gitignore"), "utf8"), "ignored/\n");
      break;
    }
    case "S4":
      assert.deepEqual([files, bytes, depth], [4, 125829382, 0]);
      break;
    case "S5": {
      assert.equal(files, 1);
      assert.deepEqual(JSON.parse(readFileSync(join(root, "scenario.json"), "utf8")), {
        project: "../S2",
        tabs: [0, 1, 2, 3, 4],
        languageServices: 1,
        panels: ["streaming", "idle"],
      });
      break;
    }
    case "S6":
      assert.equal(files, 603);
      verifyReplay(root);
      break;
    case "S7":
      verifyGit(root);
      break;
  }
}

function searchChecks(id: Scenario) {
  const types = new Map<string, number>();
  const twins: string[] = [];
  let hits = 0,
    ignoredHits = 0;

  function observe(name: string, content: Buffer) {
    const count = content.toString().split("EDDIE_NEEDLE").length - 1;
    hits += count;
    if (name.startsWith("ignored/")) ignoredHits += count;
    if (basename(name) === "service.go") twins.push(name);
    if (id === "S2") {
      const ext = extname(name);
      types.set(ext, (types.get(ext) ?? 0) + 1);
      const match = /\/item-(\d{5})\.[a-z]+$/.exec(name);
      assert(match);
      const i = Number(match[1]);
      assert.equal(content.length, i < 7600 ? 10486 : 10485);
      assert.equal(count, i % 400 === 17 ? 1 : 0);
    } else assert.equal(content.length, name === ".gitignore" ? 9 : 256);
  }
  function result() {
    if (id === "S2") {
      for (const ext of ["ts", "go", "py", "rs", "java", "swift", "cs", "sql", "html", "md"]) {
        assert.equal(types.get(`.${ext}`), 1000);
      }
      assert.equal(hits, 25);
    }
    if (id === "S3") {
      assert.deepEqual(twins, ["api/orders/service.go", "archive/orders/service.go"]);
      assert.deepEqual([hits, hits - ignoredHits], [104, 101]);
    }
    return { hits, ignoredHits };
  }
  return { observe, result };
}

export function inspect(base: string, id: Scenario) {
  const root = join(base, id);
  assert(lstatSync(root).isDirectory());
  const hash = createHash("sha256");
  const links: Record<string, string> = {};
  const search = searchChecks(id);
  let files = 0,
    depth = 0,
    bytes = 0;

  function walk(directory: string, level: number) {
    assert(level <= 12, "Directory deeper than any declared sample");
    depth = Math.max(depth, level);
    const entries = readdirSync(join(root, directory), { withFileTypes: true });
    entries.sort((a, b) =>
      Buffer.compare(Buffer.from(a.name.normalize()), Buffer.from(b.name.normalize())),
    );
    for (const entry of entries) {
      const name = join(directory, entry.name).normalize();
      const path = join(root, name);
      if (entry.name === ".git") {
        assert(entry.isDirectory() && (id === "S6" || id === "S7") && level === 1);
        continue;
      }
      if (entry.isSymbolicLink()) {
        assert.equal(id, "S7");
        const target = readlinkSync(path);
        links[name] = target;
        hash.update(JSON.stringify(["link", name, target]));
      } else if (entry.isDirectory()) {
        hash.update(JSON.stringify(["dir", name]));
        if (id === "S7" && name === "shop/restricted") {
          assert.equal(lstatSync(path).mode & 0o777, 0);
        } else walk(name, level + 1);
      } else {
        assert(entry.isFile(), "Refuse special files");
        const content = readFileSync(path);
        hash.update(JSON.stringify(["file", name, content.length])).update(content);
        files++;
        bytes += content.length;
        if (id === "S4") verifyLargeFile(name, content);
        if (id === "S2" || id === "S3") {
          search.observe(name, content);
        }
      }
    }
  }

  walk("", 0);
  assert.deepEqual(links, id === "S7" ? expectedLinks : {});
  const { hits, ignoredHits } = search.result();
  assertInput(root, id, files, bytes, depth);
  const summary = {
    files,
    bytes,
    depth,
    links: Object.keys(links).length,
    hits,
    ignoredHits,
    sha256: hash.digest("hex"),
  };
  assert.deepEqual(summary, expected.scenarios[id], "corpus differs from expected.json");
  return summary;
}
