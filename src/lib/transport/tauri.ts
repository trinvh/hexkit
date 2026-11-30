import { invoke } from "@tauri-apps/api/core";

/** Desktop build's `runAction` transport: the Tauri `run_action` command. */
export function runTransport<TResult>(
  action: string,
  params: Record<string, unknown>,
): Promise<TResult> {
  return invoke<TResult>("run_action", { action, params });
}
