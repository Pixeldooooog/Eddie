// A blank manual worksheet and a strict summary, no terminal or account access.
const shared = [
  "freshSyntheticRoot",
  "accountUnavailable",
  "visibleSelection",
  "unsavedChoice",
  "dragPaths",
  "noAutoSubmit",
  "inputMethod",
  "pasteAndResize",
  "locationAndReturn",
  "declinedChange",
  "approvedEdit",
  "reviewUndo",
  "interrupt",
  "abnormalExit",
  "continueSyntheticSession",
] as const;
type Agent = "claude" | "codex";
type Mark = "pass" | "fail" | "blocked" | "untested";
export function worksheet(provider: Agent) {
  const keys = provider === "codex" ? [...shared, "separateTarget", "selectedDiffOnly"] : shared;
  return {
    provider,
    cliVersion: "",
    commit: "",
    checks: Object.fromEntries(keys.map((k) => [k, "untested" as Mark])),
  };
}
export function summarize(provider: Agent, value: unknown) {
  const model = worksheet(provider),
    fields = Object.keys(model.checks);
  if (typeof value !== "object" || !value || Array.isArray(value))
    throw new Error("Expected observations");
  const row = value as ReturnType<typeof worksheet>;
  if (
    row.provider !== provider ||
    Object.keys(row).length !== 4 ||
    typeof row.cliVersion !== "string" ||
    !/^(?:\d+\.\d+\.\d+(?:[-+][0-9A-Za-z.-]+)?)?$/.test(row.cliVersion) ||
    typeof row.commit !== "string" ||
    !/^(?:[a-f0-9]{7,40})?$/.test(row.commit) ||
    !row.checks ||
    typeof row.checks !== "object" ||
    Object.keys(row.checks).length !== fields.length
  )
    throw new Error("Unexpected worksheet fields");
  const counts = { pass: 0, fail: 0, blocked: 0, untested: 0 };
  for (const key of fields) {
    const mark = row.checks[key];
    if (!mark || typeof mark !== "string" || !Object.hasOwn(counts, mark))
      throw new Error("Invalid observation");
    counts[mark]++;
  }
  return { ...counts, complete: !!row.cliVersion && !!row.commit && counts.pass === fields.length };
}
if (import.meta.main) {
  const [provider, mode, ...extra] = process.argv.slice(2);
  if (
    (provider !== "claude" && provider !== "codex") ||
    extra.length ||
    !["blank", "check"].includes(mode ?? "")
  )
    throw new Error("Usage: bun tests/live/experience.ts claude|codex blank|check");
  if (mode === "blank") console.log(JSON.stringify(worksheet(provider), null, 2));
  else {
    const raw = await Bun.stdin.text();
    if (raw.length > 4096) throw new Error("Worksheet too large");
    let parsed: unknown;
    try {
      parsed = JSON.parse(raw);
    } catch {
      throw new Error("Expected JSON worksheet");
    }
    const report = summarize(provider, parsed);
    console.log(JSON.stringify(report));
    if (!report.complete) process.exitCode = 2;
  }
}
