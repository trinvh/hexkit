import { MonitorDown } from "lucide-react";
import { RELEASES_URL } from "../../lib/version";
import type { ToolDefinition } from "../../tools/types";

/** Shown in the web build in place of a tool that can't run in a browser. */
export function DesktopOnly({ tool }: { tool: ToolDefinition }) {
  const Icon = tool.icon;
  return (
    <div className="flex h-full flex-col items-center justify-center gap-5 p-10 text-center">
      <div className="flex size-16 items-center justify-center rounded-2xl border border-border bg-surface text-accent">
        <Icon className="size-7" />
      </div>
      <div className="max-w-md space-y-1.5">
        <h2 className="text-lg font-semibold text-fg">{tool.name} needs the desktop app</h2>
        <p className="text-sm text-fg-muted">{tool.desktopOnly}</p>
      </div>
      <a
        href={RELEASES_URL}
        target="_blank"
        rel="noreferrer"
        className="inline-flex items-center gap-2 rounded-lg bg-accent px-4 py-2 text-sm font-medium text-accent-fg transition-colors hover:bg-accent-hover"
      >
        <MonitorDown className="size-4" />
        Download Hexkit for desktop
      </a>
    </div>
  );
}
