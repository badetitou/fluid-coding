import { useEffect, useRef } from 'react';
import { Link } from 'react-router-dom';
import type { TaskComposerController } from '../../pages/now/useTaskComposer';
import { hasProposal } from '../../pages/now/taskComposer';
import { ProposalCard } from '../now/ProposalCard';
import { AgentActivity } from './AgentActivity';
import { IntakeQuestionCard } from './IntakeQuestionCard';
import { Markdown } from './Markdown';
import { prefersReducedMotion } from './intakeModel';
import '../../styles/dock-intake.css';

interface IntakePaneProps {
  controller: TaskComposerController;
  /** "Fluid Agent · Claude": printed above every agent reply. */
  agentLabel: string;
}

/** The Create a task conversation in the panel: messages, live run, questions, then the proposed card. */
export function IntakePane({ controller, agentLabel }: IntakePaneProps) {
  const { messages, phase, draft, set, progress, sent, conversationId, offline, notice, error } = controller;
  const questions = controller.questions ?? [];
  const proposed = hasProposal(draft, set);
  const asking = phase === 'asking';
  const end = useRef<HTMLDivElement>(null);

  // Follow the conversation: the newest turn, the live activity or the card stays in view.
  useEffect(() => {
    end.current?.scrollIntoView({ block: 'end', behavior: prefersReducedMotion() ? 'auto' : 'smooth' });
  }, [messages.length, phase, proposed, progress, questions.length]);

  return (
    <section className="intake-pane" aria-label="New task conversation">
      {notice ? (
        <p className="dock-notice intake-notice" role="status">
          {notice.text} <Link to="/tasks">Open the board</Link>
        </p>
      ) : null}
      {messages.length === 0 && !asking ? (
        <div className="intake-empty">
          <h2>Describe a task</h2>
          <p>{offline
            ? 'Creating a task needs the server: run with VITE_API_MODE=server.'
            : 'Say what should change. The agent drafts a task and asks if something is unclear.'}</p>
        </div>
      ) : null}
      <ol className="intake-log" aria-live="polite">
        {/* While asking, the latest user turn belongs to the live run below, not to this log. */}
        {(asking ? messages.slice(0, -1) : messages).map((message, index) => (
          <li key={index} className={`intake-msg ${message.role === 'user' ? 'user' : 'agent'}`}>
            <span className="intake-who">{message.role === 'user' ? 'You' : agentLabel}</span>
            <Markdown className="intake-body" source={message.content} />
          </li>
        ))}
        {asking ? (
          <li className="intake-live">
            <AgentActivity turns={progress} pendingPrompt={sent} agent={agentLabel} busy
              conversationId={conversationId} />
          </li>
        ) : null}
        {questions.length > 0 && !asking ? (
          <li className="intake-card">
            <IntakeQuestionCard questions={questions} disabled={offline} onSubmit={controller.answerQuestions} />
          </li>
        ) : null}
        {proposed ? (
          <li className="intake-card intake-proposal">
            <ProposalCard draft={draft} set={set} busy={phase !== 'proposed'} onCreate={controller.create}
              onDiscard={controller.discard} />
          </li>
        ) : null}
      </ol>
      {error ? <p className="dock-notice" role="alert">{error}</p> : null}
      <div ref={end} className="intake-end" aria-hidden="true" />
    </section>
  );
}
