import type { ResolvedTheme } from "./theme";
import { getTool } from "../tools/registry";

/** How the web build was opened, from its URL query string. */
export interface WebLaunch {
  /** `?embed=<toolId>`: render only this tool (landing-page embeds). */
  embed?: string;
  /** `?tool=<toolId>`: open the full app on this tool. */
  tool?: string;
  /** `?theme=dark|light`: match the host page without saving the choice. */
  theme?: ResolvedTheme;
}

/** Parse the web app's query string; unknown tool ids and themes are ignored. */
export function parseWebLaunch(search: string): WebLaunch {
  const params = new URLSearchParams(search);
  const knownTool = (id: string | null) => (id && getTool(id) ? id : undefined);
  const theme = params.get("theme");
  return {
    embed: knownTool(params.get("embed")),
    tool: knownTool(params.get("tool")),
    theme: theme === "dark" || theme === "light" ? theme : undefined,
  };
}

/**
 * Initial input for an embedded tool, so visitors to its landing page see a
 * result straight away instead of an empty form. Applied through the store's
 * one-shot seed, the same path smart-detect uses.
 */
export function embedSeed(toolId: string, nowMs: number): string | undefined {
  if (toolId === "unix-time") return String(Math.floor(nowMs / 1000));
  return undefined;
}
