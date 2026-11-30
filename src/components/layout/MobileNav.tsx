import { useEffect } from "react";
import { Sidebar } from "./Sidebar";

interface MobileNavProps {
  open: boolean;
  onClose: () => void;
}

/** The sidebar as a slide-over drawer, used below the `md` breakpoint. */
export function MobileNav({ open, onClose }: MobileNavProps) {
  useEffect(() => {
    if (!open) return;
    function onKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") onClose();
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [open, onClose]);

  if (!open) return null;

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Tools"
      className="fixed inset-0 z-40 flex md:hidden"
    >
      <div className="h-full max-w-[85vw] shadow-2xl">
        <Sidebar onNavigate={onClose} />
      </div>
      <button
        type="button"
        aria-label="Close tools menu"
        onClick={onClose}
        className="flex-1 bg-black/45"
      />
    </div>
  );
}
