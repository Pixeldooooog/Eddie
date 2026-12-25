import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { generate, seed, version } from "../../benchmarks/fixtures/generate.js";
import { inspect } from "../../benchmarks/fixtures/inspect.js";

const here = import.meta.dirname;
const [provider, mode, ...extra] = process.argv.slice(2);
if (
  (provider !== "claude" && provider !== "codex") ||
  (mode && mode !== "--public-help") ||
  extra.length
) {
  throw new Error("Usage: bun tests/live/run.ts claude|codex [--public-help]");
}
const target = resolve(process.env.CARGO_TARGET_DIR ?? join(here, "target"));
process.env.CARGO_TARGET_DIR = target;
const bin = Bun.which(provider);
const variable = provider === "codex" ? "EDDIE_CODEX_BIN" : "EDDIE_CLAUDE_BIN";
if (bin) process.env[variable] = bin;
else delete process.env[variable];
process.env.EDDIE_PROVIDER = provider;
const build = (cmd: string[]) => {
  const result = Bun.spawnSync(cmd, {
    cwd: here,
    env: process.env,
    stdin: "ignore",
    stdout: "inherit",
    stderr: "inherit",
  });
  if (result.exitCode !== 0) throw new Error("Build failed");
};
build([process.execPath, "build.ts"]);
build(["cargo", "build", "--locked", "--profile", "measure"]);
const base = mkdtempSync(join(tmpdir(), "eddie-s7-"));
generate(base, "S7");
const sample = inspect(base, "S7");
writeFileSync(
  join(base, "manifest.json"),
  JSON.stringify({ version, seed, scenarios: { S7: sample } }),
);
const shop = join(base, "S7", "shop");
process.env.EDDIE_SYNTHETIC_SHOP = shop;
console.log("仅使用本次合成项目", shop);
const app = Bun.spawn([join(target, "measure", "eddie-terminal-probe"), ...(mode ? [mode] : [])], {
  cwd: shop,
  env: process.env,
  stdin: "ignore",
  stdout: "inherit",
  stderr: "inherit",
});
process.exitCode = await app.exited;
