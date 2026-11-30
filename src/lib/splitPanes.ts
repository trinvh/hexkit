/**
 * Two equal panes: side by side from the `md` breakpoint up, stacked top and
 * bottom on phones. Callers add the height (`h-full`, `min-h-0 flex-1`, …).
 */
export const SPLIT_PANES =
  "grid grid-cols-1 grid-rows-2 divide-y divide-border md:grid-cols-2 md:grid-rows-1 md:divide-x md:divide-y-0";
