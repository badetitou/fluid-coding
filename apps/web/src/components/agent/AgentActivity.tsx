import { Fragment, useState } from 'react';
import type { ChatTurn } from '@fluid-coding/contracts';
import { Breadcrumbs } from './Breadcrumbs';
import { AttachmentChips } from './AttachmentChips';
import { ToolCalls } from './ToolCalls';
import { Markdown } from './Markdown';
import { Icon } from '../Icon';
import { resolveRunView, transcriptBlocks } from './activityModel';

interface AgentActivityProps {
  turns: ChatTurn[];
  pendingPrompt: string | null;
  agent?: string;
  busy: boolean;
  conversationId?: string | null;
}

function UserTurn({ prompt, attachments = [], messageKey }: { prompt: string; attachments?: ChatTurn['attachments']; messageKey?: string }) {
  return <article className="chat-turn is-user" data-message-key={messageKey}><div className="chat-avatar">Y</div>
    <div className="chat-content"><span className="chat-author">You</span><Markdown source={prompt} /><AttachmentChips attachments={attachments} /></div></article>;
}

function AgentTurn({ turn, agent, conversationId, messageKey }: { turn?: ChatTurn; agent: string; conversationId?: string | null; messageKey?: string }) {
  // A turn still running is stored as `pending`: its text and tool calls fill in as the run goes.
  const [path, setPath] = useState<string[]>([]);
  const working = !turn || turn.pending;
  const view = turn ? resolveRunView(turn, path, agent) : null;
  const atRoot = !view || view.path.length === 0;
  const messages = view?.messages ?? [];
  const blocks = view ? transcriptBlocks(messages, view.tools) : [];
  return <article className="chat-turn is-agent" data-message-key={messageKey}><div className="chat-avatar" aria-hidden="true"><Icon name="sparkle" size={14} /></div>
    <div className="chat-content"><span className="chat-author">{agent}</span>
      {view && !atRoot ? <Breadcrumbs crumbs={view.crumbs} onNavigate={(depth) => setPath(view.path.slice(0, depth))} /> : null}
      {blocks.map((block) => block.kind === 'tools'
        ? <ToolCalls key={`tools-${block.tools[0]?.id}`} tools={block.tools} conversationId={conversationId} onOpen={(id) => setPath([...(view?.path ?? []), id])} />
        : <Markdown key={`text-${block.index}`} source={block.text} streaming={working && atRoot && block.index === messages.length - 1} />)}
      {working && atRoot ? <div className="agent-working" role="status">
        <div className="typing-indicator" aria-label="Agent is working"><i /><i /><i /></div>
        <small>Working…</small>
      </div> : null}
    </div></article>;
}

export function AgentActivity({ turns, pendingPrompt, agent = 'Agent', busy, conversationId }: AgentActivityProps) {
  if (turns.length === 0 && !pendingPrompt) return null;
  const pending = busy && pendingPrompt && turns.at(-1)?.prompt !== pendingPrompt;
  return (
    <section className="conversation" aria-label="Conversation">
      {turns.map((turn, index) => <Fragment key={`${turn.createdAt}-${index}`}>
        <UserTurn prompt={turn.prompt} attachments={turn.attachments} messageKey={`turn-${index}-prompt`} />
        <AgentTurn turn={turn} agent={agent} conversationId={conversationId} messageKey={`turn-${index}-reply`} />
      </Fragment>)}
      {pending ? <><UserTurn prompt={pendingPrompt} /><AgentTurn agent={agent} /></> : null}
    </section>
  );
}
