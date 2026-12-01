import { Link } from 'react-router-dom';
import { Panel } from '../Panel';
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
    <Panel title="Get started" className="now-block get-started">
      <ol className="get-started-list">
        {steps.map((step) => (
          <li key={step.id} className="get-started-step" data-done={step.done}>
            <span className="get-started-mark" aria-hidden="true">{step.done ? '✓' : ''}</span>
            <span className="get-started-label">
              {step.label}
              {step.done ? <span className="sr-only"> (done)</span> : null}
            </span>
            {step.id === active ? (
              <span className="get-started-action">
                {step.id === 'agent' ? <Link to="/settings/agents" className="btn btn-primary">Connect</Link> : null}
                {step.id === 'task' ? (
                  <button type="button" className="btn btn-primary" onClick={announceOpenDock}>
                    Open agent panel
                  </button>
                ) : null}
                {step.id === 'work' ? (
                  <button
                    type="button"
                    className="btn btn-primary"
                    disabled={!nextKey || starting}
                    onClick={() => nextKey && onStart(nextKey)}
                  >
                    {starting ? 'Starting…' : 'Start work'}
                  </button>
                ) : null}
              </span>
            ) : null}
          </li>
        ))}
      </ol>
    </Panel>
  );
}
