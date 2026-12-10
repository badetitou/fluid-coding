import { cn } from '@/lib/utils';
import { segments, type ProgressLine } from './shapes';
import { NOTE } from './styles';

const SEGMENT: Record<string, string> = {
  viewed: 'bg-success',
  skimmed: 'bg-primary',
  changed: 'bg-warning',
  unviewed: 'bg-muted-foreground',
};

/** Review progress of a group: one bar of files, with the counts as text (never colour alone). */
export function ProgressBar({ progress }: { progress: ProgressLine }) {
  return (
    <div className="flex flex-wrap items-center gap-x-2.5 gap-y-1">
      <div className="flex h-2 w-[140px] flex-none overflow-hidden rounded-sm bg-accent" role="img" aria-label={progress.text}>
        {segments(progress.files).map(({ status, percent }) =>
          percent > 0 ? <span key={status} className={cn(SEGMENT[status])} data-status={status} style={{ width: `${percent}%` }} /> : null,
        )}
      </div>
      <span className={NOTE}>{progress.text}</span>
    </div>
  );
}
