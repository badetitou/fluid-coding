import { useEffect, useRef } from 'react';
import type { TaskComposerController } from '../../pages/now/useTaskComposer';
import { prefersReducedMotion } from '../../pages/now/chatMode';
import { TaskDraftCard } from './TaskDraftCard';

interface NowChatProps {
  controller: TaskComposerController;
  /** "Fluid Agent · Claude": printed above every agent reply. */
  agentLabel: string;
}

/** The Home conversation: my messages as right-aligned bubbles, the agent's replies as plain text. */
export function NowChat({ controller, agentLabel }: NowChatProps) {
  const { messages, phase, draft } = controller;
  const end = useRef<HTMLDivElement>(null);
  const turns = messages.length;

  // Follow the conversation: the newest turn, the typing indicator or the draft stays in view.
  useEffect(() => {
    const reduced = prefersReducedMotion();
    end.current?.scrollIntoView({ block: 'end', behavior: reduced ? 'auto' : 'smooth' });
  }, [turns, phase, draft]);

  return (
    <section className="now-chat" aria-label="Conversation with the Fluid Agent">
      {turns === 0 && phase === 'idle' ? (
        <p className="now-chat-empty">No messages yet. Describe a task below, or go back to Now.</p>
      ) : null}
      <ol className="now-chat-log" aria-live="polite">
        {messages.map((message, index) => (
          <li key={index} className={`now-msg ${message.role === 'user' ? 'user' : 'agent'}`}>
            <span className="now-msg-who">{message.role === 'user' ? 'You' : agentLabel}</span>
            <p className="now-msg-body">{message.content}</p>
          </li>
        ))}
        {phase === 'asking' ? (
          <li className="now-msg agent">
            <span className="now-msg-who">{agentLabel}</span>
            <p className="now-typing" role="status" aria-label="Thinking">
              <span /><span /><span />
            </p>
          </li>
        ) : null}
        {draft ? (
          <li className="now-chat-draft">
            <TaskDraftCard draft={draft} busy={phase !== 'proposed'} onCreate={controller.create}
              onDiscard={controller.discard} />
          </li>
        ) : null}
      </ol>
      <div ref={end} className="now-chat-end" aria-hidden="true" />
    </section>
  );
}
