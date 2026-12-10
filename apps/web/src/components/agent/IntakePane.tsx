import { useEffect, useRef } from 'react';
import { Link } from 'react-router-dom';
import type { TaskComposerController } from '../../pages/now/useTaskComposer';
import { hasProposal } from '../../pages/now/taskComposer';
import { ProposalCard } from '../now/ProposalCard';
import { AgentActivity } from './AgentActivity';
import { IntakeQuestionCard } from './IntakeQuestionCard';
import { Markdown } from './Markdown';
import { prefersReducedMotion } from './intakeModel';
import { cn } from '@/lib/utils';

const rise = 'motion-safe:animate-in motion-safe:fade-in motion-safe:slide-in-from-bottom-1.5 motion-safe:duration-200';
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
    <section className="flex min-w-0 flex-col gap-3 py-1" aria-label="New task conversation">
      {notice ? (
        <p className="mx-3.5 mt-2.5 mb-0 rounded-md border border-primary/45 bg-primary/10 px-2.5 py-2 text-sm text-primary" role="status">
          {notice.text} <Link to="/tasks">Open the board</Link>
        </p>
      ) : null}
      {messages.length === 0 && !asking ? (
        <div className="grid gap-1 rounded-md border border-dashed p-3.5">
          <h2 className="text-lg font-semibold">Describe a task</h2>
          <p className="text-sm break-words text-muted-foreground">{offline
            ? 'Connect to the fluid-coding server to use this.'
            : 'Say what should change. The agent drafts a task and asks if something is unclear.'}</p>
        </div>
      ) : null}
      <ol className="flex min-w-0 list-none flex-col gap-3 p-0 empty:hidden" aria-live="polite">
        {/* While asking, the latest user turn belongs to the live run below, not to this log. */}
        {(asking ? messages.slice(0, -1) : messages).map((message, index) => (
          <li key={index} className={cn('flex min-w-0 max-w-[92%] flex-col gap-1', message.role === 'user' && 'items-end self-end')}>
            <span className="text-sm text-muted-foreground">{message.role === 'user' ? 'You' : agentLabel}</span>
            <Markdown className={cn('break-words leading-normal',
              message.role === 'user' && 'rounded-lg rounded-br-sm border border-primary bg-primary/10 px-3 py-2 text-foreground')}
            source={message.content} />
          </li>
        ))}
        {asking ? (
          <li className="min-w-0">
            <AgentActivity turns={progress} pendingPrompt={sent} agent={agentLabel} busy
              conversationId={conversationId} />
          </li>
        ) : null}
        {questions.length > 0 && !asking ? (
          <li className="min-w-0 [&_.intake-question-card]:m-0">
            <IntakeQuestionCard questions={questions} disabled={offline} onSubmit={controller.answerQuestions} />
          </li>
        ) : null}
        {proposed ? (
          <li className={cn('min-w-0', rise)}>
            <ProposalCard draft={draft} set={set} busy={phase !== 'proposed'} onCreate={controller.create}
              onDiscard={controller.discard} />
          </li>
        ) : null}
      </ol>
      {error ? <p className="mx-3.5 mt-2.5 rounded-md border border-destructive/45 bg-destructive/10 px-2.5 py-2 text-sm text-destructive" role="alert">{error}</p> : null}
      <div ref={end} className="h-px scroll-mb-2" aria-hidden="true" />
    </section>
  );
}
