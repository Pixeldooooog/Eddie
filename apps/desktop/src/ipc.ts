import { invoke } from "@tauri-apps/api/core";
import { workspace } from "../../../contracts/workspace/index.js";

export async function request<T>(
  service: string,
  args: unknown,
  valid: (raw: unknown) => raw is T,
): Promise<T> {
  const raw: unknown = await invoke("request", {
    body: args === undefined ? { service } : { service, args },
  });
  if (!valid(raw)) throw "command.invalid";
  return raw;
}
export function current() {
  return request("workspace", undefined, workspace);
}
