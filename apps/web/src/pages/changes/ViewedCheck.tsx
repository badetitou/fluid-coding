import { Checkbox } from '@/components/ui/checkbox';
import { isDone, statusLabel, type ProgressStatus } from './model';
import { progressTag } from './rowStyles';

interface ViewedCheckProps {
  path: string;
  status: ProgressStatus;
  onToggle(path: string): void;
}

/** One checkbox per file; the label is spoken, the cell is a 32 px target for touch. */
export function ViewedCheck({ path, status, onToggle }: ViewedCheckProps) {
  return (
    <span className="grid min-h-8 place-items-center" title={`${path}: ${statusLabel[status]}`}>
      <Checkbox
        checked={isDone(status)}
        aria-label={`Viewed: ${path}${status === 'changed' ? ' (changed since viewed)' : ''}`}
        className="data-[state=checked]:border-success data-[state=checked]:bg-success"
        onCheckedChange={() => onToggle(path)}
      />
    </span>
  );
}

/** Text next to the path so colour is never the only signal. */
export function ProgressTag({ status }: { status: ProgressStatus }) {
  if (status !== 'changed' && status !== 'skimmed') return null;
  return <span className={progressTag({ tone: status })}>{status}</span>;
}
