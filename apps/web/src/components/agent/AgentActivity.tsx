import { Fragment } from 'react';
import type { ChatTurn } from '@fluid-coding/contracts';

interface AgentActivityProps {
  turns: ChatTurn[];
  pendingPrompt: string | null;
  agent?: string;
  busy: boolean;
}

function UserTurn({ prompt }: { prompt: string }) {
  return <article className="chat-turn is-user"><div className="chat-avatar">Y</div>
    <div className="chat-content"><span className="chat-author">You</span><p>{prompt}</p></div></article>;
}

function AgentTurn({ turn, agent }: { turn?: ChatTurn; agent: string }) {
  // A turn still running is stored as `pending` with no messages yet: show that it is working.
  const working = !turn || turn.pending;
  return <article className="chat-turn is-agent"><div className="chat-avatar" aria-hidden="true">✦</div>
    <div className="chat-content"><span className="chat-author">{agent}</span>
      {turn ? turn.messages.map((message, index) =>
        <p key={`${index}-${message.slice(0, 12)}`}>{message}</p>) : null}
      {working ? <div className="agent-working" role="status">
        <div className="typing-indicator" aria-label="Agent is working"><i /><i /><i /></div>
        <small>Working… the answer appears here when the run finishes.</small>
      </div> : null}
    </div></article>;
}

export function AgentActivity({ turns, pendingPrompt, agent = 'Agent', busy }: AgentActivityProps) {
  if (turns.length === 0 && !pendingPrompt) return null;
  const pending = busy && pendingPrompt && turns.at(-1)?.prompt !== pendingPrompt;
  return (
    <section className="conversation" aria-label="Conversation">
      {turns.map((turn, index) => <Fragment key={`${turn.createdAt}-${index}`}>
        <UserTurn prompt={turn.prompt} /><AgentTurn turn={turn} agent={agent} />
      </Fragment>)}
      {pending ? <><UserTurn prompt={pendingPrompt} /><AgentTurn agent={agent} /></> : null}
    </section>
  );
}
