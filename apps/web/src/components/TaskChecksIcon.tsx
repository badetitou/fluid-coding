import { Check, LoaderCircle, X } from 'lucide-react';
import type { ChecksState } from '@fluid-coding/contracts';
import { cn } from '@/lib/utils';
import { taskCheckPresentation } from './taskChecks/model';

interface TaskChecksIconProps {
  state: ChecksState | undefined;
}

const toneClass = { good: 'text-success', bad: 'text-destructive', pending: 'text-primary' } as const;

/** Pure CI glyph for a card: no fetching, no click, no detail. Three states have an icon. */
export function TaskChecksIcon({ state }: TaskChecksIconProps) {
  const presentation = taskCheckPresentation(state);
  if (!presentation) return null;
  const Glyph = { check: Check, cross: X, spinner: LoaderCircle }[presentation.glyph];
  return (
    <span
      className={cn('inline-grid size-4 place-items-center', toneClass[presentation.tone])}
      data-glyph={presentation.glyph}
      data-tone={presentation.tone}
      role="img"
      aria-label={presentation.label}
      title={presentation.label}
    >
      <Glyph className={cn('size-3.5', presentation.glyph === 'spinner' && 'animate-spin motion-reduce:animate-none')} strokeWidth={2.4} aria-hidden="true" />
    </span>
  );
}
