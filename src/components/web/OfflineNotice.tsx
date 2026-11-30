import { MonitorDown, ShieldCheck } from "lucide-react";
import { RELEASES_URL } from "../../lib/version";

/**
 * Web-build footer: states that tools run locally and links to the desktop
 * app. Replaces the version/update footer, which only makes sense on desktop.
 */
export function OfflineNotice({ children }: { children?: React.ReactNode }) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-x-3 gap-y-1 border-t border-border px-3 py-2 text-xs text-fg-subtle">
      <span
        className="inline-flex items-center gap-1.5"
        title="Every tool runs in this browser tab via WebAssembly. Nothing you paste is uploaded."
      >
        <ShieldCheck className="size-3.5 text-accent" />
        Runs in your browser · nothing leaves this device
      </span>
      <span className="inline-flex items-center gap-3">
        {children}
        <a
          href={RELEASES_URL}
          target="_blank"
          rel="noreferrer"
          className="inline-flex items-center gap-1.5 text-fg-muted transition-colors hover:text-fg"
        >
          <MonitorDown className="size-3.5" />
          Desktop app
        </a>
      </span>
    </div>
  );
}
