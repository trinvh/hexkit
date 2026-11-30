import { Suspense } from "react";
import { ExternalLink } from "lucide-react";
import { Toaster } from "sonner";
import { getTool } from "../../tools/registry";
import { TabContext } from "../../lib/tabContext";
import { useTheme } from "../../lib/theme";
import { DesktopOnly } from "./DesktopOnly";
import { OfflineNotice } from "./OfflineNotice";

interface EmbedShellProps {
  toolId: string;
}

/**
 * A single tool with no sidebar, tabs or palette, for embedding on the landing
 * site's tool pages (`/app/?embed=<toolId>`). The tab id isn't in the store,
 * so `useToolState` keeps state in memory and never persists it.
 */
export function EmbedShell({ toolId }: EmbedShellProps) {
  const resolved = useTheme((s) => s.resolved);
  const tool = getTool(toolId);
  if (!tool) return null;
  const Component = tool.component;

  return (
    <div className="flex h-screen w-screen flex-col overflow-hidden bg-canvas text-fg">
      <main className="min-h-0 flex-1 overflow-auto">
        {tool.desktopOnly || !Component ? (
          <DesktopOnly tool={tool} />
        ) : (
          <Suspense fallback={null}>
            <TabContext.Provider value={`embed:${tool.id}`}>
              <Component />
            </TabContext.Provider>
          </Suspense>
        )}
      </main>
      <OfflineNotice>
        <a
          href={`${import.meta.env.BASE_URL}?tool=${tool.id}`}
          target="_blank"
          rel="noreferrer"
          className="inline-flex items-center gap-1.5 text-fg-muted transition-colors hover:text-fg"
        >
          <ExternalLink className="size-3.5" />
          All tools
        </a>
      </OfflineNotice>
      <Toaster theme={resolved} position="bottom-right" closeButton />
    </div>
  );
}
