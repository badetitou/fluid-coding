import { useEffect, useRef } from 'react';
import type { AnnotationSource } from './useDiffAnnotations';
import type { FileNotes } from './model';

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
      <p className="diff-notes" role="status" ref={status} tabIndex={-1}>
        Loading annotations…
      </p>
    );
  }
  if (source.phase === 'error') {
    return (
      <p className="diff-notes is-error" role="alert">
        <span>Annotations unavailable: {source.message}</span>
        <button type="button" className="btn btn-small" onClick={() => {
            retried.current = true;
            onRetry();
          }}>
          Try again
        </button>
      </p>
    );
  }
  const skipped = source.unavailable > 0 ? `${source.unavailable} source${source.unavailable === 1 ? '' : 's'} unavailable. ` : '';
  if (!notes || !notes.any) {
    const scope = notes?.scope ? ` (${notes.scope})` : '';
    return (
      <p className="diff-notes" role="status">
        {skipped}No annotations for this file: none found{scope}.
      </p>
    );
  }
  const folds = notes.folds.length;
  const chips = notes.chips.length;
  return (
    <div className="diff-notes">
      <span role="status">
        {skipped}
        {chips} chip{chips === 1 ? '' : 's'}, {folds} fold{folds === 1 ? '' : 's'}.{notes.note ? ` ${notes.note}` : ''}
      </span>
      <button type="button" className="btn btn-small" onClick={onNext}>
        Next annotation
      </button>
    </div>
  );
}
