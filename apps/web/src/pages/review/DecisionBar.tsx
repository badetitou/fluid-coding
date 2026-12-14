import { useState } from 'react';
import type { Task } from '@fluid-coding/contracts';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import type { DecisionPlan } from './model';
import { barNeedsAttention, barOpen } from './model';
import { DecisionComment } from './DecisionComment';
import { DecisionDiscard } from './DecisionDiscard';
import { DecisionIntegration } from './DecisionIntegration';
import { DecisionToggle } from './DecisionToggle';
import { MainDirtyAlert } from './MainDirtyAlert';
import { useBarCollapsed } from './useBarCollapsed';
import type { useDecision } from './useDecision';

interface DecisionBarProps {
  task: Task;
  plan: DecisionPlan;
  decision: ReturnType<typeof useDecision>;
  /** Asks the forge again for the pull request status. */
  onRetry: () => void;
}

/**
 * Discreet sticky bar at the foot of Review, right-aligned and collapsible: comment (re-runs the agent), merge or
 * open the pull request, discard the branch. Messages and the comment box keep it open so they are never hidden.
 */
export function DecisionBar({ task, plan, decision, onRetry }: DecisionBarProps) {
  const [writing, setWriting] = useState(false);
  const [collapsed, setCollapsed] = useBarCollapsed();
  const { busy, refusal, notice, dirtyFiles } = decision;
  const working = busy !== null;
  const attention = barNeedsAttention({ writing, refusal, notice, dirtyFiles });
  const open = barOpen(collapsed, attention);

  return (
    <section
      className="sticky bottom-0 z-5 mt-3 ml-auto grid w-fit max-w-full justify-items-end gap-1.5 max-[720px]:w-full data-[writing=true]:max-[720px]:static"
      data-writing={writing}
      aria-label="Decide this review"
    >
      <DecisionToggle expanded={open} locked={attention} onToggle={() => setCollapsed(!collapsed)} />
      <div
        id="decision-bar-body"
        hidden={!open}
        className="grid max-w-full gap-2 rounded-md border bg-card/90 px-2.5 py-2 shadow-sm backdrop-blur-sm max-[720px]:w-full"
      >
        {writing ? (
          <DecisionComment
            sending={busy === 'comment'}
            disabled={working}
            onCancel={() => setWriting(false)}
            onSend={(text) => decision.comment(text).then(() => setWriting(false))}
          />
        ) : null}
        {dirtyFiles ? <MainDirtyAlert files={dirtyFiles} retrying={busy === 'merge'} onRetry={() => void decision.merge(null)} /> : null}
        {refusal ? (
          <Alert variant="destructive" role="alert" className="px-3 py-2">
            <AlertDescription>{refusal}</AlertDescription>
          </Alert>
        ) : null}
        {notice ? (
          <p className="m-0 text-sm text-(--ink-2) [overflow-wrap:anywhere]" role="status">
            {notice}
          </p>
        ) : null}
        <div className="flex flex-wrap items-center justify-end gap-2">
          {plan.canComment ? (
            <Button
              type="button"
              variant="outline"
              className="max-[720px]:min-h-11 max-[720px]:flex-auto"
              aria-expanded={writing}
              aria-controls="decision-comment"
              disabled={working}
              onClick={() => setWriting((value) => !value)}
            >
              Comment
            </Button>
          ) : null}
          <DecisionIntegration plan={plan} decision={decision} onRetry={onRetry} />
          <DecisionDiscard task={task} busy={working} discarding={busy === 'discard'} onDiscard={() => void decision.discard()} />
        </div>
      </div>
    </section>
  );
}
