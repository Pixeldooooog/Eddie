import { chmodSync, existsSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { generate, seed, version } from "../../benchmarks/fixtures/generate.js";
import { inspect } from "../../benchmarks/fixtures/inspect.js";
import { git } from "../../benchmarks/fixtures/projects.js";

const here = import.meta.dirname;
const [provider, option, ...extra] = process.argv.slice(2);
const check = provider === "--check-trial";
const mode = check ? provider : option;
if (
  extra.length ||
  (check
    ? option !== undefined
    : (provider !== "claude" && provider !== "codex") ||
      (mode !== undefined && mode !== "--public-help" && mode !== "--trial"))
) {
  throw new Error(
    "Usage: bun tests/live/run.ts claude|codex [--public-help|--trial] or --check-trial",
  );
}
const target = resolve(process.env.CARGO_TARGET_DIR ?? join(here, "target"));
process.env.CARGO_TARGET_DIR = target;
if (provider === "claude" || provider === "codex") {
  const bin = Bun.which(provider);
  const variable = provider === "codex" ? "EDDIE_CODEX_BIN" : "EDDIE_CLAUDE_BIN";
  if (bin) process.env[variable] = bin;
  else delete process.env[variable];
  process.env.EDDIE_PROVIDER = provider;
}
function build(cmd: string[]) {
  const result = Bun.spawnSync(cmd, {
    cwd: here,
    env: process.env,
    stdin: "ignore",
    stdout: "inherit",
    stderr: "inherit",
  });
  if (result.exitCode !== 0) throw new Error("Build failed");
}
build([process.execPath, "build.ts"]);
build(["cargo", "build", "--locked", ...(check ? [] : ["--profile", "measure"])]);
const base = mkdtempSync(join(tmpdir(), "eddie-s7-"));
const shop = join(base, "S7", "shop");
try {
  generate(base, "S7");
  const sample = inspect(base, "S7");
  // Capture Git only in the fresh, verified fixture, before any external program can edit it.
  const service = "api/orders/service.go";
  const history =
    check || mode === "--trial"
      ? {
          head: git(shop, "show", `HEAD:${service}`),
          index: git(shop, "show", `:${service}`),
        }
      : undefined;
  writeFileSync(
    join(base, "manifest.json"),
    JSON.stringify({ version, seed, scenarios: { S7: sample }, history }),
  );
  process.env.EDDIE_SYNTHETIC_SHOP = shop;
  if (!check) console.log("仅使用本次合成项目", shop);
  const binary = join(target, check ? "debug" : "measure", "eddie-terminal-probe");
  const app = Bun.spawn([binary, ...(mode ? [mode] : [])], {
    cwd: shop,
    env: process.env,
    stdin: "ignore",
    stdout: "inherit",
    stderr: "inherit",
  });
  process.exitCode = await app.exited;
} finally {
  if (check) {
    const restricted = join(shop, "restricted");
    if (existsSync(restricted)) chmodSync(restricted, 0o700);
    rmSync(base, { recursive: true });
  }
}
