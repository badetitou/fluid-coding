import { Fragment } from 'react';
import type { ChatTurn } from '@fluid-coding/contracts';
import { ToolCalls } from './ToolCalls';
import { visibleMessages } from './activityModel';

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
  // A turn still running is stored as `pending`: its text and tool calls fill in as the run goes.
  const working = !turn || turn.pending;
  const messages = turn ? visibleMessages(turn) : [];
  return <article className="chat-turn is-agent"><div className="chat-avatar" aria-hidden="true">✦</div>
    <div className="chat-content"><span className="chat-author">{agent}</span>
      {turn ? <ToolCalls tools={turn.tools} /> : null}
      {messages.map((message, index) =>
        <p key={`${index}-${message.slice(0, 12)}`} className={working && index === messages.length - 1 ? 'is-streaming' : undefined}>{message}</p>)}
      {working ? <div className="agent-working" role="status">
        <div className="typing-indicator" aria-label="Agent is working"><i /><i /><i /></div>
        <small>Working…</small>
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
