/**
 * Tailwind class strings of the shell skeleton (ADR-0082). Desktop is above 720 px: the stage rail sits
 * left or right of the content. At 720 px and below it is a bottom tab bar above the home indicator, and
 * the safe-area insets (`--safe-*`, set in styles/mobile.css) keep every bar clear of the notch.
 */
import type { RailPosition } from '@fluid-coding/contracts';
import { cn } from '@/lib/utils';

/** The window grid: top bar, rail and main column; on a phone the rail takes the last row. */
export const appShell = (rail: RailPosition) =>
  cn(
    'grid h-dvh grid-cols-1 grid-rows-[auto_minmax(0,1fr)_auto] overflow-hidden min-[721px]:grid-rows-[auto_minmax(0,1fr)]',
    rail === 'right'
      ? 'min-[721px]:grid-cols-[minmax(0,1fr)_var(--rail)]'
      : 'min-[721px]:grid-cols-[var(--rail)_minmax(0,1fr)]',
  );

export const shellMain = (rail: RailPosition) =>
  cn(
    'col-start-1 row-start-2 grid h-full min-h-0 min-w-0 grid-rows-[minmax(0,1fr)_auto] overflow-hidden',
    rail !== 'right' && 'min-[721px]:col-start-2',
  );

/** Content and the agent dock side by side; under 900 px an open dock becomes a bottom sheet. */
export const shellBody =
  'flex min-h-0 min-w-0 items-stretch overflow-hidden max-[900px]:data-[dock=open]:flex-col';

/**
 * The page area is a size container (the Home grid switches on its width, not the viewport). When the
 * dock sheet is full on a narrow window the page folds away entirely.
 */
export const shellContent =
  'min-w-0 flex-1 overflow-auto px-5 pt-[22px] pb-10 outline-none [container:content/inline-size] min-[1181px]:px-[30px] min-[1181px]:pt-[26px] min-[1181px]:pb-12 max-[900px]:in-data-[dock=open]:min-h-24 max-[900px]:in-data-[dock=open]:flex-[1_1_0] max-[720px]:overflow-x-hidden max-[720px]:px-3.5 max-[720px]:pt-4 max-[720px]:pb-8 max-[720px]:[overflow-wrap:anywhere]';

/** Applied to the body: a full dock sheet on a narrow window leaves no room for the page. */
export const shellBodySheetFull =
  'max-[900px]:data-[dock=open]:has-[[data-sheet=full]]:[&>main]:min-h-0 max-[900px]:data-[dock=open]:has-[[data-sheet=full]]:[&>main]:flex-[0_0_0] max-[900px]:data-[dock=open]:has-[[data-sheet=full]]:[&>main]:overflow-hidden max-[900px]:data-[dock=open]:has-[[data-sheet=full]]:[&>main]:p-0';

/** Title bar: the native macOS shell draws under the traffic lights, so the bar starts after them. */
export const topbar =
  'col-span-full row-start-1 flex max-h-8 max-[720px]:max-h-none items-center justify-between gap-4 border-b bg-(--topbar-bg) pt-[calc(8px+var(--safe-top))] pr-[calc(14px+var(--safe-right))] pb-2 pl-[calc(14px+var(--safe-left))] max-[720px]:relative min-[721px]:py-2 min-[721px]:px-3.5 min-[901px]:px-6 [html[data-shell=mac]_&]:pl-[calc(8px+var(--mac-traffic-width,80px))] [html[data-shell=mac][data-fullscreen=true]_&]:pl-3.5 min-[901px]:[html[data-shell=mac][data-fullscreen=true]_&]:pl-6';

export const topbarGroup = 'flex flex-wrap items-center gap-2.5';

export const statusBar =
  'relative flex min-h-[30px] items-center justify-between gap-3.5 border-t bg-(--bg-2) px-3.5 py-[5px] text-sm text-muted-foreground max-[720px]:overflow-x-auto max-[720px]:pr-[calc(14px+var(--safe-right))] max-[720px]:pl-[calc(14px+var(--safe-left))] min-[901px]:px-[22px]';

// Below 720px the bar scrolls sideways: the group stays on one line and never shrinks, so nothing wraps.
export const statusGroup = 'flex flex-wrap items-center gap-2.5 max-[720px]:shrink-0 max-[720px]:flex-nowrap max-[720px]:whitespace-nowrap';
