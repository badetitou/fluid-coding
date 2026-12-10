import { Button } from '@/components/ui/button';
import { Link } from 'react-router-dom';
import { analysisHref } from '../../lib/analysisUrl';

interface SessionsActionsProps {
  selectedIds: readonly string[];
  canClear: boolean;
  onClear(): void;
}

/** Header actions of the Sessions panel: analyse the selection, or forget every session. */
export function SessionsActions({ selectedIds, canClear, onClear }: SessionsActionsProps) {
  return (
    <div className="flex items-center gap-2.5">
      {selectedIds.length ? (
        <Button asChild variant="link" size="sm">
          <Link to={analysisHref([...selectedIds])}>Analyze ({selectedIds.length})</Link>
        </Button>
      ) : null}
      {canClear ? (
        <Button type="button" variant="link" size="sm" onClick={onClear}>
          Clear all
        </Button>
      ) : null}
    </div>
  );
}
