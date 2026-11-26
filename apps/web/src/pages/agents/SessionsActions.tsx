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
    <div className="sessions-actions">
      {selectedIds.length ? (
        <Link className="text-link" to={analysisHref([...selectedIds])}>
          Analyser ({selectedIds.length})
        </Link>
      ) : null}
      {canClear ? (
        <button type="button" className="text-link session-clear" onClick={onClear}>
          Clear all
        </button>
      ) : null}
    </div>
  );
}
