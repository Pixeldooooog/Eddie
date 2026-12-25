import { execFileSync } from "node:child_process";
import { chmodSync, mkdirSync, symlinkSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const stamp = "2026-12-24T00:00:00Z";
const identity = "Eddie Synthetic";
const email = "fixture@example.invalid";

// Keep the user's Git config, identity, signing settings and hooks out of synthetic repositories.
export function git(cwd: string, ...args: string[]) {
  return execFileSync(
    "git",
    [
      "-c",
      "core.hooksPath=/dev/null",
      "-c",
      "core.fsmonitor=false",
      "-c",
      "core.autocrlf=false",
      "-c",
      "core.filemode=false",
      "-c",
      "core.quotePath=false",
      ...args,
    ],
    {
      cwd,
      env: {
        PATH: process.env.PATH,
        LC_ALL: "C",
        GIT_CONFIG_NOSYSTEM: "1",
        GIT_CONFIG_GLOBAL: "/dev/null",
        GIT_OPTIONAL_LOCKS: "0",
        GIT_TERMINAL_PROMPT: "0",
        GIT_AUTHOR_NAME: identity,
        GIT_AUTHOR_EMAIL: email,
        GIT_AUTHOR_DATE: stamp,
        GIT_COMMITTER_NAME: identity,
        GIT_COMMITTER_EMAIL: email,
        GIT_COMMITTER_DATE: stamp,
      },
      timeout: 15_000,
      maxBuffer: 1024 ** 2,
      encoding: "utf8",
      stdio: ["ignore", "pipe", "pipe"],
    },
  );
}

function baseline(directory: string) {
  git(directory, "init", "--quiet", "-b", "main", "--template=", "--object-format=sha1");
  git(directory, "add", "--all");
  git(directory, "commit", "--quiet", "-m", "Synthetic baseline");
}

export function makeReplay(root: string) {
  for (const project of ["alpha", "beta", "gamma"]) {
    const dir = join(root, project);
    mkdirSync(join(dir, "src"), { recursive: true });
    const stream = Buffer.alloc(10 * 1024 ** 2, 32);
    for (let i = 0; i < stream.length; i += 128) {
      stream.write(`${project} order ${i / 128} processing`, i);
      stream[i + 127] = 10;
    }
    for (let n = 0; n < 200; n++) {
      const name = `src/item-${String(n).padStart(3, "0")}.ts`;
      writeFileSync(join(dir, name), `// ${project}\nexport const order = ${n};\n`);
      stream.write(`${project} ${name}:2 ${" ".repeat(12)}`, n * 409 * 128);
    }
    writeFileSync(join(root, `${project}.log`), stream);
    baseline(dir);
    for (let n = 0; n < 50; n++) {
      writeFileSync(
        join(dir, `src/item-${String(n).padStart(3, "0")}.ts`),
        `// ${project}\nexport const order = ${n + 1};\n`,
      );
    }
  }
}

function handler(project: string) {
  const lines = Array.from({ length: 80 }, (_, i) => `// ${project} — order line ${i + 1}`);
  lines[0] = "package orders";
  lines[5] = "type Store interface { Save(string) error }";
  lines[41] = "func submit(store Store, id string) error {";
  lines[42] = '    if id == "" { return nil }';
  lines[51] = `    order := "${project} 基线订单🍎:" + id`;
  lines[58] = "    // Two submissions reuse the same identifier.";
  lines[59] = "    return store.Save(order)";
  lines[60] = "}";
  return `${lines.join("\n")}\n`;
}

export function makeConflictProjects(root: string) {
  const shop = join(root, "shop");
  for (const name of ["shop", "other"]) {
    const dir = join(root, name, "api/orders");
    mkdirSync(dir, { recursive: true });
    writeFileSync(join(dir, "handler.go"), handler(name));
  }
  baseline(join(root, "other"));
  for (const dir of ["api/orders/testdata", "api/users", "web/orders", "资料", "links"]) {
    mkdirSync(join(shop, dir), { recursive: true });
  }
  const servicePath = join(shop, "api/orders/service.go");
  const service = `package orders\nconst Region = 0\n${"// unchanged line\n".repeat(12)}const Retries = 0\n`;
  writeFileSync(servicePath, service);
  writeFileSync(join(shop, "api/users/service.go"), "package users\n");
  writeFileSync(join(shop, "api/orders/testdata/order.json"), '{"id":"test-1"}\n');
  writeFileSync(join(shop, "web/orders/client.ts"), "export const count = 1;\n");
  writeFileSync(join(shop, "资料/带 空格.ts"), 'const item = "订单🍎e\u0301";\r\n');
  writeFileSync(join(shop, ".env.example"), "API_KEY=FAKE_EDDIE_TEST_ONLY\n");
  writeFileSync(join(shop, ".gitignore"), "/restricted/\n");
  symlinkSync("../api/orders/handler.go", join(shop, "links/handler.go"));
  symlinkSync("..", join(shop, "links/loop"));
  symlinkSync("../../other/api/orders/handler.go", join(shop, "links/external"));
  symlinkSync("../absent.go", join(shop, "links/missing"));
  baseline(shop);
  const staged = service.replace("Region = 0", "Region = 1");
  writeFileSync(servicePath, staged);
  git(shop, "add", "api/orders/service.go");
  writeFileSync(servicePath, staged.replace("Retries = 0", "Retries = 2"));
  writeFileSync(join(shop, "untracked.md"), "Local draft before the session.\n");
  mkdirSync(join(shop, "restricted"));
  chmodSync(join(shop, "restricted"), 0);
}
