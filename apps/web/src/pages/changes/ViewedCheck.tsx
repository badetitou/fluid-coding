import { isDone, statusLabel, type ProgressStatus } from './model';

interface ViewedCheckProps {
  path: string;
  status: ProgressStatus;
  onToggle(path: string): void;
}

/** One checkbox per file; the label is spoken, the cell is a 32 px target for touch. */
export function ViewedCheck({ path, status, onToggle }: ViewedCheckProps) {
  return (
    <label className="viewed-check" title={`${path}: ${statusLabel[status]}`}>
      <input
        type="checkbox"
        checked={isDone(status)}
        aria-label={`Viewed: ${path}${status === 'changed' ? ' (changed since viewed)' : ''}`}
        onChange={() => onToggle(path)}
      />
    </label>
  );
}

/** Text next to the path so colour is never the only signal. */
export function ProgressTag({ status }: { status: ProgressStatus }) {
  if (status !== 'changed' && status !== 'skimmed') return null;
  return (
    <span className="progress-tag" data-progress={status}>
      {status === 'changed' ? 'changed' : 'skimmed'}
    </span>
  );
}
