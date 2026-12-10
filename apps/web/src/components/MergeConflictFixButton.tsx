import { LoaderCircle, Wrench } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { useMergeConflictFix } from '../hooks/useMergeConflictFix';

interface MergeConflictFixButtonProps {
  taskKey: string;
}

/** One-click request to fix a merge conflict on a task in merge conflict status. */
export function MergeConflictFixButton({ taskKey }: MergeConflictFixButtonProps) {
  const fix = useMergeConflictFix(taskKey);
  return (
    <div className="grid justify-items-start gap-1.5">
      <Button
        type="button"
        variant="outline"
        size="sm"
        aria-label="Fix merge conflict"
        aria-busy={fix.pending}
        title="Ask the agent to fix the merge conflict now, without a plan step"
        disabled={fix.pending}
        onClick={() => void fix.request()}
      >
        {fix.pending ? <LoaderCircle className="animate-spin motion-reduce:animate-none" aria-hidden="true" /> : <Wrench aria-hidden="true" />}
        <span>{fix.pending ? 'Sending fix request…' : 'Fix merge conflict'}</span>
      </Button>
      {fix.error ? (
        <p className="text-sm text-destructive [overflow-wrap:anywhere]" role="alert">
          {fix.error}
        </p>
      ) : null}
    </div>
  );
}
