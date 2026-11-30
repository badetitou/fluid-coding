import type { ChildCounts } from '@fluid-coding/contracts';
import { progressAriaText, progressLabel, progressSegments } from '../lib/taskNesting';

interface TaskProgressProps {
  counts: ChildCounts;
}

/** Segmented bar (done, in progress, open) with the `2/5 done` text. Counts come from the server. */
export function TaskProgress({ counts }: TaskProgressProps) {
  const label = progressLabel(counts);
  if (!label) return null;
  const segments = progressSegments(counts);
  return (
    <div className="task-progress">
      <div
        className="task-progress-bar"
        role="progressbar"
        aria-label="Sub-task progress"
        aria-valuemin={0}
        aria-valuemax={counts.total}
        aria-valuenow={counts.done}
        aria-valuetext={progressAriaText(counts)}
      >
        <span className="task-progress-done" style={{ flexGrow: segments.done }} />
        <span className="task-progress-doing" style={{ flexGrow: segments.inProgress }} />
        <span className="task-progress-open" style={{ flexGrow: segments.open }} />
      </div>
      <span className="task-progress-text">{label}</span>
    </div>
  );
}
