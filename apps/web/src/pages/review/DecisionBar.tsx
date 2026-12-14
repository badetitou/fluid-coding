import { useState } from 'react';
import { ExternalLink } from 'lucide-react';
import type { Task } from '@fluid-coding/contracts';
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from '@/components/ui/alert-dialog';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import type { DecisionPlan } from './model';
import { discardConfirmation, existingStateLabel } from './model';
import { DecisionComment } from './DecisionComment';
import { MainDirtyAlert } from './MainDirtyAlert';
import type { useDecision } from './useDecision';

interface DecisionBarProps {
  task: Task;
  plan: DecisionPlan;
  decision: ReturnType<typeof useDecision>;
  /** Asks the forge again for the pull request status. */
  onRetry: () => void;
}

const note = 'm-0 text-sm [overflow-wrap:anywhere]';
const action = 'max-[720px]:min-h-11 max-[720px]:flex-auto';

/** Sticky bar at the foot of Review: comment (re-runs the agent), merge or open the pull request, discard the branch. */
export function DecisionBar({ task, plan, decision, onRetry }: DecisionBarProps) {
  const [writing, setWriting] = useState(false);
  const { busy, refusal, notice, dirtyFiles } = decision;
  const working = busy !== null;
  const { integration } = plan;
  const confirmation = discardConfirmation(task);
  const why = plan.blocked ? (
    <span id="decision-merge-why" className={note}>
      {plan.blocked}
    </span>
  ) : null;
  const primary = (label: string, doing: string, doingLabel: string, run: () => void) => (
    <>
      <Button
        type="button"
        className={action}
        disabled={working || plan.pending || plan.blocked !== null}
        aria-describedby={plan.blocked ? 'decision-merge-why' : undefined}
        onClick={run}
      >
        {busy === doing ? doingLabel : plan.pending ? 'Reading changes…' : label}
      </Button>
      {why}
    </>
  );

  return (
    <section
      className="sticky bottom-0 z-5 mt-3 grid gap-2 rounded-md border bg-card px-3 py-2.5 shadow-[0_-6px_16px_color-mix(in_srgb,var(--bg)_60%,transparent)] data-[writing=true]:max-[720px]:static data-[writing=true]:max-[720px]:shadow-none"
      data-writing={writing}
      aria-label="Decide this review"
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
        <p className={`${note} text-(--ink-2)`} role="status">
          {notice}
        </p>
      ) : null}
      <div className="flex flex-wrap items-center gap-2">
        {plan.canComment ? (
          <Button
            type="button"
            variant="outline"
            className={action}
            aria-expanded={writing}
            aria-controls="decision-comment"
            disabled={working}
            onClick={() => setWriting((open) => !open)}
          >
            Comment
          </Button>
        ) : null}
        {integration.kind === 'merge' ? (
          primary('Merge into main', 'merge', 'Merging…', () => void decision.merge(null))
        ) : integration.kind === 'open' ? (
          primary('Open pull request', 'pull-request', 'Opening…', () => void decision.openRequest(null))
        ) : integration.kind === 'existing' ? (
          <Button asChild variant="outline" className={action}>
            <a href={integration.request.url} target="_blank" rel="noreferrer">
              Pull request #{integration.request.number} · {existingStateLabel(integration.request.state)} <ExternalLink aria-hidden="true" />
            </a>
          </Button>
        ) : integration.kind === 'unavailable' ? (
          <>
            <span className={`${note} text-(--ink-2)`} role="status">
              PR status unavailable.
            </span>
            <Button type="button" variant="outline" className={action} onClick={onRetry}>
              Retry
            </Button>
          </>
        ) : integration.url ? (
          <Button asChild className={action}>
            <a href={integration.url} target="_blank" rel="noreferrer">
              Open pull request <ExternalLink aria-hidden="true" />
            </a>
          </Button>
        ) : (
          <span className={`${note} text-(--ink-2)`}>No pull request is linked yet. Ask the agent to open one.</span>
        )}
        <AlertDialog>
          <AlertDialogTrigger asChild>
            <Button type="button" variant="destructive" className={`${action} ml-auto max-[720px]:ml-0`} disabled={working}>
              {busy === 'discard' ? 'Discarding…' : 'Discard branch'}
            </Button>
          </AlertDialogTrigger>
          <AlertDialogContent>
            <AlertDialogHeader>
              <AlertDialogTitle>{confirmation.title}</AlertDialogTitle>
              <AlertDialogDescription>{confirmation.message}</AlertDialogDescription>
            </AlertDialogHeader>
            <AlertDialogFooter>
              <AlertDialogCancel>Cancel</AlertDialogCancel>
              <AlertDialogAction variant="destructive" onClick={() => void decision.discard()}>
                {confirmation.confirmLabel}
              </AlertDialogAction>
            </AlertDialogFooter>
          </AlertDialogContent>
        </AlertDialog>
      </div>
    </section>
  );
}
