import { useMergeConflictFix } from '../hooks/useMergeConflictFix';

interface MergeConflictFixButtonProps {
  taskKey: string;
}

/** Hammer-and-screw icon. Decorative: the button's label carries the meaning. */
function FixIcon() {
  return (
    <svg
      className="merge-fix-icon"
      viewBox="0 0 24 24"
      width="14"
      height="14"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      focusable="false"
    >
      <path d="M14 10l-8 8a2 2 0 0 1-3-3l8-8" />
      <path d="M13 4l7 3-2 2-3-1-2 2-1-3z" />
      <circle cx="19" cy="18" r="2.5" />
      <path d="M19 15.5v-1M19 21.5v1" />
    </svg>
  );
}

/** One-click request to fix a merge conflict on a task in merge conflict status. */
export function MergeConflictFixButton({ taskKey }: MergeConflictFixButtonProps) {
  const fix = useMergeConflictFix(taskKey);
  return (
    <div className="merge-fix">
      <button
        type="button"
        className="btn btn-small merge-fix-button"
        aria-label="Fix merge conflict"
        aria-busy={fix.pending}
        title="Ask the agent to fix the merge conflict now, without a plan step"
        disabled={fix.pending}
        onClick={() => void fix.request()}
      >
        <FixIcon />
        <span>{fix.pending ? 'Sending fix request…' : 'Fix merge conflict'}</span>
      </button>
      {fix.error ? (
        <p className="task-chats-error" role="alert">
          {fix.error}
        </p>
      ) : null}
    </div>
  );
}
