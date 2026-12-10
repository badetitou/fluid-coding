/** Tailwind class strings shared by the plugin-result and findings components (one place for the look). */
export const NOTE = 'm-0 text-sm leading-relaxed text-muted-foreground [overflow-wrap:anywhere]';
export const BOX = 'flex min-w-0 flex-col gap-2 rounded-lg border bg-secondary/40 px-3 py-2.5';
export const ROW = 'flex min-w-0 flex-wrap items-center gap-x-3 gap-y-1.5';
export const LIST = 'm-0 flex list-none flex-col gap-1 p-0';
export const FOCUS = 'focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring';
export const DISABLED = 'aria-disabled:cursor-default aria-disabled:opacity-55';
/** The body of a result page: its blocks ease in one after the other. */
export const BODY = 'flex min-w-0 flex-col gap-3.5 focus:outline-none motion-safe:[&>*]:animate-pr-in';
/** Rows of the virtual lists of a review shape (the list itself sets its height from `--pr-h`). */
export const VROWS = 'h-(--pr-h) [&_.vlist-row]:cursor-default';
