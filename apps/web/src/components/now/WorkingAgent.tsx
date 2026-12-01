import type { Now } from '@fluid-coding/contracts';
import { agentPill, elapsedLabel } from '../../pages/now/model';
import { Pill } from '../Pill';

type Agent = NonNullable<Now['currentAgent']>;

interface WorkingAgentProps {
  agent: Agent;
  nowMs: number;
  onOpenConversation: (sessionId: string) => void;
}

/** The agent half of the Working block: session, status, last activity, one action. */
export function WorkingAgent({ agent, nowMs, onOpenConversation }: WorkingAgentProps) {
  const age = elapsedLabel(agent.updatedAt, nowMs);
  const pill = agentPill(agent.status);
  const element = (
    <Pill tone={pill.tone} dot mono={false}>
      {pill.label}
    </Pill>
  );
  return (
    <div className="now-agent">
      <p className="now-agent-title">{agent.title}</p>
      <div className="now-agent-status">
        {agent.status === 'waiting' ? (
          <a className="now-pill-link" href="#now-to-review">
            {element}
          </a>
        ) : (
          element
        )}
        <span className="now-muted">
          {agent.provider} · {age ? `last activity ${age}` : 'last activity unknown'}
        </span>
      </div>
      <div className="now-actions">
        <button
          type="button"
          className="btn btn-primary"
          onClick={() => onOpenConversation(agent.sessionId)}
        >
          Open conversation
        </button>
      </div>
    </div>
  );
}
