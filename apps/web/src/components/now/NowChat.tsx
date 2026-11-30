import { useEffect, useRef } from 'react';
import type { TaskComposerController } from '../../pages/now/useTaskComposer';
import { prefersReducedMotion } from '../../pages/now/chatMode';
import { AgentActivity } from '../agent/AgentActivity';
import { Markdown } from '../agent/Markdown';
import { IntakeQuestionCard } from '../agent/IntakeQuestionCard';
import { ProposalCard } from './ProposalCard';
import { hasProposal } from '../../pages/now/taskComposer';

interface NowChatProps {
  controller: TaskComposerController;
  /** "Fluid Agent · Claude": printed above every agent reply. */
  agentLabel: string;
}

/** The Home conversation: my messages as right-aligned bubbles, the agent's replies as a live run. */
export function NowChat({ controller, agentLabel }: NowChatProps) {
  const { messages, phase, draft, set, progress, sent, conversationId, offline } = controller;
  const questions = controller.questions ?? [];
  const proposed = hasProposal(draft, set);
  const asking = phase === 'asking';
  const end = useRef<HTMLDivElement>(null);
  const turns = messages.length;

  // Follow the conversation: the newest turn, the live activity or the draft stays in view.
  useEffect(() => {
    const reduced = prefersReducedMotion();
    end.current?.scrollIntoView({ block: 'end', behavior: reduced ? 'auto' : 'smooth' });
  }, [turns, phase, proposed, progress, questions.length]);

  return (
    <section className="now-chat" aria-label="Conversation with the Fluid Agent">
      {turns === 0 && phase === 'idle' ? (
        <p className="now-chat-empty">No messages yet. Describe a task below, or go back to Now.</p>
      ) : null}
      <ol className="now-chat-log" aria-live="polite">
        {/* While asking, the latest user turn belongs to the live run below, not to this short log. */}
        {(asking ? messages.slice(0, -1) : messages).map((message, index) => (
          <li key={index} className={`now-msg ${message.role === 'user' ? 'user' : 'agent'}`}>
            <span className="now-msg-who">{message.role === 'user' ? 'You' : agentLabel}</span>
            <Markdown className="now-msg-body" source={message.content} />
          </li>
        ))}
        {asking ? (
          <li className="now-activity">
            <AgentActivity turns={progress} pendingPrompt={sent} agent={agentLabel} busy
              conversationId={conversationId} />
          </li>
        ) : null}
        {questions.length > 0 && !asking ? (
          <li className="now-chat-questions">
            <IntakeQuestionCard questions={questions} disabled={offline}
              onSubmit={(answer) => controller.answerQuestions(answer)} />
          </li>
        ) : null}
        {proposed ? (
          <li className="now-chat-draft">
            <ProposalCard draft={draft} set={set} busy={phase !== 'proposed'} onCreate={controller.create}
              onDiscard={controller.discard} />
          </li>
        ) : null}
      </ol>
      <div ref={end} className="now-chat-end" aria-hidden="true" />
    </section>
  );
}
