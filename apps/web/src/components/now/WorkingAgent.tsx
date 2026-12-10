import type { Now } from '@fluid-coding/contracts';
import { agentPill, elapsedLabel } from '../../pages/now/model';
import { MessageSquare } from 'lucide-react';
import { Pill } from '../Pill';
import { Button } from '../ui/button';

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
    <div className="flex min-w-0 flex-col gap-2.5">
      <p className="text-lg font-bold [overflow-wrap:anywhere]">{agent.title}</p>
      <div className="flex flex-wrap items-center gap-2.5">
        {agent.status === 'waiting' ? (
          <a className="inline-flex rounded-full outline-none focus-visible:ring-2 focus-visible:ring-ring" href="#now-to-review">
            {element}
          </a>
        ) : (
          element
        )}
        <span className="text-sm text-muted-foreground">
          {agent.provider} · {age ? `last activity ${age}` : 'last activity unknown'}
        </span>
      </div>
      <div>
        <Button onClick={() => onOpenConversation(agent.sessionId)}>
          <MessageSquare /> Open conversation
        </Button>
      </div>
    </div>
  );
}
