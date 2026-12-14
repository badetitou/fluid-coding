import { ExternalLink } from 'lucide-react';
import { Button } from '@/components/ui/button';
import type { DecisionPlan } from './model';
import { existingStateLabel } from './model';
import type { useDecision } from './useDecision';

interface DecisionIntegrationProps {
  plan: DecisionPlan;
  decision: ReturnType<typeof useDecision>;
  onRetry: () => void;
}

const note = 'm-0 text-sm [overflow-wrap:anywhere]';
const action = 'max-[720px]:min-h-11 max-[720px]:flex-auto';

/** The merge, open-pull-request, existing-request or retry control for the task under review. */
export function DecisionIntegration({ plan, decision, onRetry }: DecisionIntegrationProps) {
  const { busy } = decision;
  const { integration } = plan;
  const primary = (label: string, doing: string, doingLabel: string, run: () => void) => (
    <>
      <Button
        type="button"
        className={action}
        disabled={busy !== null || plan.pending || plan.blocked !== null}
        aria-describedby={plan.blocked ? 'decision-merge-why' : undefined}
        onClick={run}
      >
        {busy === doing ? doingLabel : plan.pending ? 'Reading changes…' : label}
      </Button>
      {plan.blocked ? (
        <span id="decision-merge-why" className={note}>
          {plan.blocked}
        </span>
      ) : null}
    </>
  );
  if (integration.kind === 'merge') return primary('Merge into main', 'merge', 'Merging…', () => void decision.merge(null));
  if (integration.kind === 'open') return primary('Open pull request', 'pull-request', 'Opening…', () => void decision.openRequest(null));
  if (integration.kind === 'existing') {
    return (
      <Button asChild variant="outline" className={`${action} h-auto min-w-0 whitespace-normal [overflow-wrap:anywhere]`}>
        <a href={integration.request.url} target="_blank" rel="noreferrer">
          Pull request #{integration.request.number} · {existingStateLabel(integration.request.state)} <ExternalLink aria-hidden="true" />
        </a>
      </Button>
    );
  }
  if (integration.kind === 'checking') {
    return (
      <Button type="button" className={action} disabled>
        Checking pull request…
      </Button>
    );
  }
  if (integration.kind === 'unavailable') {
    return (
      <>
        <span className={`${note} text-(--ink-2)`} role="status">
          PR status unavailable.
        </span>
        <Button type="button" variant="outline" className={action} onClick={onRetry}>
          Retry
        </Button>
      </>
    );
  }
  return integration.url ? (
    <Button asChild className={action}>
      <a href={integration.url} target="_blank" rel="noreferrer">
        Open pull request <ExternalLink aria-hidden="true" />
      </a>
    </Button>
  ) : (
    <span className={`${note} text-(--ink-2)`}>No pull request is linked yet. Ask the agent to open one.</span>
  );
}
