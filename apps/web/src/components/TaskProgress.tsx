import type { ChildCounts } from '@fluid-coding/contracts';
import { progressAriaText, progressLabel, progressSegments } from '../lib/taskNesting';

interface TaskProgressProps {
  counts: ChildCounts;
}

const segment = 'min-w-0 transition-[flex-grow] duration-200 motion-reduce:transition-none';

/** Segmented bar (done, in progress, open) with the `2/5 done` text. Counts come from the server. */
export function TaskProgress({ counts }: TaskProgressProps) {
  const label = progressLabel(counts);
  if (!label) return null;
  const segments = progressSegments(counts);
  return (
    <div className="flex min-w-0 items-center gap-2 max-[480px]:flex-col max-[480px]:items-stretch max-[480px]:gap-1">
      <div
        className="flex h-1.5 min-w-0 flex-1 overflow-hidden rounded-full bg-border"
        role="progressbar"
        aria-label="Sub-task progress"
        aria-valuemin={0}
        aria-valuemax={counts.total}
        aria-valuenow={counts.done}
        aria-valuetext={progressAriaText(counts)}
      >
        <span className={`${segment} bg-success`} style={{ flexGrow: segments.done }} />
        <span className={`${segment} bg-primary`} style={{ flexGrow: segments.inProgress }} />
        <span className={`${segment} bg-border`} style={{ flexGrow: segments.open }} />
      </div>
      <span className="shrink-0 text-sm text-muted-foreground">{label}</span>
    </div>
  );
}
