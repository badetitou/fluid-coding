import { Link } from 'react-router-dom';
import { Check } from 'lucide-react';
import { Panel } from '../Panel';
import { Button } from '../ui/button';
import { cn } from '@/lib/utils';
import { announceOpenDock } from '../../lib/agentEvents';
import { currentStep, type GetStartedStep } from '../../pages/now/getStarted';

interface GetStartedProps {
  steps: GetStartedStep[];
  /** Key of the todo task Start work would run, if any. */
  nextKey: string | null;
  starting: boolean;
  onStart: (key: string) => void;
}

/** New-project checklist on Home: three steps, the first undone one carries the action. */
export function GetStarted({ steps, nextKey, starting, onStart }: GetStartedProps) {
  const active = currentStep(steps);
  return (
    <Panel title="Get started" className="min-w-0">
      <ol className="flex flex-col gap-2.5">
        {steps.map((step) => (
          <li key={step.id} className="flex min-w-0 flex-wrap items-center gap-2.5 text-muted-foreground" data-done={step.done}>
            <span
              className={cn(
                'grid size-5 shrink-0 place-items-center rounded-full border text-primary transition-colors motion-reduce:transition-none',
                step.done && 'border-primary bg-primary/15',
              )}
              aria-hidden="true"
            >
              {step.done ? <Check className="size-3" /> : null}
            </span>
            <span className={cn('min-w-0 [overflow-wrap:anywhere]', step.done && 'line-through')}>
              {step.label}
              {step.done ? <span className="sr-only"> (done)</span> : null}
            </span>
            {step.id === active ? (
              <span className="ml-auto">
                {step.id === 'agent' ? (
                  <Button asChild>
                    <Link to="/settings/agents">Connect</Link>
                  </Button>
                ) : null}
                {step.id === 'task' ? <Button onClick={announceOpenDock}>Open agent panel</Button> : null}
                {step.id === 'work' ? (
                  <Button disabled={!nextKey || starting} onClick={() => nextKey && onStart(nextKey)}>
                    {starting ? 'Starting…' : 'Start work'}
                  </Button>
                ) : null}
              </span>
            ) : null}
          </li>
        ))}
      </ol>
    </Panel>
  );
}
