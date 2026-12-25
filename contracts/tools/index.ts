import { type Panel, panel } from "../panels/index.js";

export * from "./debug.js";
export * from "./git.js";
export function shell(v: unknown): v is Panel & { provider: "shell" } {
  return (
    panel(v) &&
    v.provider === "shell" &&
    (v.cwd === "" ||
      (!v.cwd.startsWith("/") &&
        v.cwd.split("/").every((p) => p !== "" && p !== "." && p !== "..")))
  );
}
