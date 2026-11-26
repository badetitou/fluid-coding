import type { ReactNode } from 'react';
import type { Now } from '@fluid-coding/contracts';
import { agentPill, elapsedLabel } from '../../pages/now/model';
import { EmptyState } from '../EmptyState';
import { Panel } from '../Panel';
import { Pill } from '../Pill';

type Agent = NonNullable<Now['currentAgent']>;

interface CurrentAgentCardProps {
  agent: Agent | null;
  error: string | null;
  nowMs: number;
  onOpenConversation: (sessionId: string) => void;
  onOpenDock: () => void;
  onRetry: () => void;
}

const TITLE = (
  <>
    <span className="now-marker">1</span> Current agent
  </>
);

export function CurrentAgentCard({
  agent,
  error,
  nowMs,
  onOpenConversation,
  onOpenDock,
  onRetry,
}: CurrentAgentCardProps) {
  let body: ReactNode;
  if (error) {
    body = (
      <div className="now-error">
        <p role="alert">{error}</p>
        <button type="button" className="btn" onClick={onRetry}>
          Retry
        </button>
      </div>
    );
  } else if (!agent) {
    body = (
      <EmptyState
        title="No agent run yet."
        detail="Start a task or open the agent dock."
        action={
          <button type="button" className="btn" onClick={onOpenDock}>
            Open dock
          </button>
        }
      />
    );
  } else {
    body = <AgentFields agent={agent} nowMs={nowMs} onOpenConversation={onOpenConversation} />;
  }

  return (
    <Panel title={TITLE} className="now-card now-card-agent">
      {body}
    </Panel>
  );
}

interface AgentFieldsProps {
  agent: Agent;
  nowMs: number;
  onOpenConversation: (sessionId: string) => void;
}

function AgentFields({ agent, nowMs, onOpenConversation }: AgentFieldsProps) {
  const age = elapsedLabel(agent.updatedAt, nowMs);
  return (
    <div className="now-agent">
      <p className="now-agent-title">{agent.title}</p>
      <dl className="now-kv">
        <dt>Provider</dt>
        <dd>{agent.provider}</dd>
        <dt>Task</dt>
        <dd>
          <code>{agent.taskKey}</code>
        </dd>
        <dt>Trust</dt>
        <dd>{agent.trust}</dd>
        <dt>Turns</dt>
        <dd>{agent.turnCount}</dd>
      </dl>
      <div className="now-agent-status">
        <StatusPill status={agent.status} />
        <span className="now-muted">{age ? `last activity ${age}` : 'last activity unknown'}</span>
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

function StatusPill({ status }: { status: Agent['status'] }) {
  const pill = agentPill(status);
  const element = (
    <Pill tone={pill.tone} dot mono={false}>
      {pill.label}
    </Pill>
  );
  return status === 'waiting' ? (
    <a className="now-pill-link" href="#now-to-review">
      {element}
    </a>
  ) : (
    element
  );
}
