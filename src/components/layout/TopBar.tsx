import { useState, type MouseEvent } from "react";
import { Menu as MenuIcon, Search, Wand2, MoreVertical } from "lucide-react";
import { useApp } from "../../store/app";
import { getTool } from "../../tools/registry";
import { detectFromClipboard } from "../../lib/detect";
import { ThemeToggle } from "../ui/ThemeToggle";
import { Menu, type MenuItem } from "../ui/Menu";
import { pinMenuItems } from "../../lib/toolMenu";
import { cn } from "../../lib/cn";
import { CliStatusBadge } from "../cli/CliStatusBadge";
import { useCliStatus } from "../../lib/useCliStatus";
import { IS_WEB } from "../../lib/platform";

type MenuState = { x: number; y: number; items: MenuItem[] };

interface TopBarProps {
  onOpenCli: () => void;
  /** Opens the tool drawer; its button only shows below the `md` breakpoint. */
  onOpenNav: () => void;
}

export function TopBar({ onOpenCli, onOpenNav }: TopBarProps) {
  const activeToolId = useApp((s) => s.activeToolId);
  const togglePalette = useApp((s) => s.togglePalette);
  const pinned = useApp((s) => s.pinned);
  const togglePinned = useApp((s) => s.togglePinned);
  const openInNewTab = useApp((s) => s.openInNewTab);
  const tool = getTool(activeToolId);
  const [menu, setMenu] = useState<MenuState | null>(null);
  const { state: cliState } = useCliStatus();

  function openToolMenu(event: MouseEvent) {
    const rect = event.currentTarget.getBoundingClientRect();
    setMenu({
      x: rect.right,
      y: rect.bottom + 4,
      items: pinMenuItems(activeToolId, pinned, togglePinned, openInNewTab),
    });
  }

  return (
    <header className="flex h-14 shrink-0 items-center gap-2 border-b border-border px-3 sm:gap-3 md:px-5">
      <button
        type="button"
        onClick={onOpenNav}
        aria-label="Open tools menu"
        title="Tools"
        className={cn(
          "inline-flex size-8 shrink-0 items-center justify-center rounded-lg border border-border md:hidden",
          "text-fg-muted transition-colors hover:border-border-strong hover:text-fg",
        )}
      >
        <MenuIcon className="size-4" />
      </button>
      <button
        type="button"
        onClick={openToolMenu}
        aria-label="Tool actions"
        title="Tool actions"
        className={cn(
          "inline-flex size-8 shrink-0 items-center justify-center rounded-lg border border-border",
          "text-fg-muted transition-colors hover:border-border-strong hover:text-fg",
        )}
      >
        <MoreVertical className="size-4" />
      </button>
      <div className="min-w-0 flex-1">
        <h1 className="truncate text-sm font-semibold text-fg">{tool?.name}</h1>
        <p className="hidden truncate text-xs text-fg-muted sm:block">{tool?.description}</p>
      </div>
      
      <button
        type="button"
        onClick={detectFromClipboard}
        aria-label="Detect"
        title="Detect the right tool from clipboard contents"
        className={cn(
          "inline-flex shrink-0 items-center gap-2 rounded-lg border border-border px-2.5 py-1.5 sm:px-3",
          "text-xs text-fg-muted transition-colors hover:border-border-strong hover:text-fg",
        )}
      >
        <Wand2 className="size-3.5 text-accent" />
        <span className="hidden sm:inline">Detect</span>
      </button>
      <button
        type="button"
        onClick={togglePalette}
        aria-label="Search"
        className={cn(
          "inline-flex shrink-0 items-center gap-2 rounded-lg border border-border px-2.5 py-1.5 sm:px-3",
          "text-xs text-fg-muted transition-colors hover:border-border-strong hover:text-fg",
        )}
      >
        <Search className="size-3.5" />
        <span className="hidden sm:inline">Search</span>
        <kbd className="ml-1 hidden rounded bg-surface-2 px-1.5 py-0.5 font-mono text-[10px] text-fg-subtle md:inline">
          ⌘K
        </kbd>
      </button>
      {!IS_WEB && <CliStatusBadge state={cliState} onClick={onOpenCli} />}
      <ThemeToggle />
      {menu && (
        <Menu
          x={menu.x}
          y={menu.y}
          items={menu.items}
          onClose={() => setMenu(null)}
        />
      )}
    </header>
  );
}
