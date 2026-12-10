import { useEffect, useRef } from 'react';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';
import type { AnnotationSource } from './useDiffAnnotations';
import type { FileNotes } from './model';

/** The status line classes shared by the notes bar and the diff's own notices. */
export const notesLine =
  'm-0 flex flex-wrap items-center justify-between gap-2 border-b border-line-soft px-3.5 py-1.5 font-sans text-sm text-(--ink-2) [overflow-wrap:anywhere] outline-none focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-ring';

interface DiffNotesBarProps {
  source: AnnotationSource;
  notes: FileNotes | null;
  onNext: () => void;
  onRetry: () => void;
}

/** One line under the header: annotation loading, failure, absence ("none found"), counts and the jump button. */
export function DiffNotesBar({ source, notes, onNext, onRetry }: DiffNotesBarProps) {
  // "Try again" unmounts with the error: hand focus to the status line that replaces it.
  const status = useRef<HTMLParagraphElement>(null);
  const retried = useRef(false);
  useEffect(() => {
    if (source.phase === 'loading' && retried.current) {
      retried.current = false;
      status.current?.focus();
    }
  }, [source.phase]);
  if (source.phase === 'none') return null;
  if (source.phase === 'loading') {
    return (
      <p className={notesLine} role="status" ref={status} tabIndex={-1}>
        Loading annotations…
      </p>
    );
  }
  if (source.phase === 'error') {
    return (
      <p className={cn(notesLine, 'text-destructive')} role="alert">
        <span>Annotations unavailable: {source.message}</span>
        <Button
          type="button"
          variant="outline"
          size="xs"
          onClick={() => {
            retried.current = true;
            onRetry();
          }}
        >
          Try again
        </Button>
      </p>
    );
  }
  const skipped = source.unavailable > 0 ? `${source.unavailable} source${source.unavailable === 1 ? '' : 's'} unavailable. ` : '';
  if (!notes || !notes.any) {
    const scope = notes?.scope ? ` (${notes.scope})` : '';
    return (
      <p className={notesLine} role="status">
        {skipped}No annotations for this file: none found{scope}.
      </p>
    );
  }
  const folds = notes.folds.length;
  const chips = notes.chips.length;
  return (
    <div className={notesLine}>
      <span role="status">
        {skipped}
        {chips} chip{chips === 1 ? '' : 's'}, {folds} fold{folds === 1 ? '' : 's'}.{notes.note ? ` ${notes.note}` : ''}
      </span>
      <Button type="button" variant="outline" size="xs" onClick={onNext}>
        Next annotation
      </Button>
    </div>
  );
}
