/** Tailwind class strings of the stage rail (ADR-0082): a narrow icon column, a bottom tab bar on a phone. */
import type { RailPosition } from '@fluid-coding/contracts';
import { cn } from '@/lib/utils';

export const navRail = (rail: RailPosition) =>
  cn(
    'relative z-[4] col-start-1 row-start-3 flex w-full flex-row items-center gap-0 border-t bg-(--bg-2) pr-(--safe-right) pb-(--safe-bottom) pl-(--safe-left)',
    'min-[721px]:sticky min-[721px]:top-0 min-[721px]:z-auto min-[721px]:row-start-2 min-[721px]:flex-col min-[721px]:gap-2 min-[721px]:border-t-0 min-[721px]:bg-(--rail-bg) min-[721px]:px-[3px] min-[721px]:py-3',
    rail === 'right' ? 'min-[721px]:col-start-2 min-[721px]:border-l' : 'min-[721px]:border-r',
  );

/** A list of the rail: a column on desktop, dissolved into the bar on a phone. */
export const navList = 'flex w-full flex-col gap-1 max-[720px]:contents';

/** One slot of the rail: equal share of the bottom bar on a phone. */
export const navCell = 'max-[720px]:min-w-0 max-[720px]:flex-1';

export const railSpacer = 'flex-1 max-[720px]:hidden';

const item =
  'group relative flex w-full flex-col items-center justify-center rounded-md py-1.5 text-center max-[720px]:min-h-[52px] max-[720px]:min-w-0 max-[720px]:gap-[3px]';

export const navItem = (active: boolean) =>
  cn(
    item,
    active
      ? 'bg-(--teal-dim) text-primary hover:bg-(--teal-dim) hover:text-primary'
      : 'text-muted-foreground hover:bg-card hover:text-foreground',
  );

/** The name shows under the glyph on a phone only; the narrow rail keeps it for assistive tech. */
export const navLabel =
  'absolute size-px overflow-hidden whitespace-nowrap [clip-path:inset(50%)] max-[720px]:static max-[720px]:size-auto max-[720px]:max-w-full max-[720px]:text-xs max-[720px]:text-ellipsis max-[720px]:[clip-path:none]';

const badge =
  'absolute top-px right-0 min-w-4 rounded-full px-[3px] text-center text-xs/4 font-bold max-[720px]:top-1 max-[720px]:right-1';

export const navBadge = (tone: 'danger' | 'violet') =>
  cn(badge, tone === 'violet' ? 'bg-(--violet-dim) text-info' : 'bg-(--red-dim) text-destructive');
