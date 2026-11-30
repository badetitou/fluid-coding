import { useEffect, useRef, type KeyboardEvent } from 'react';
import { Link } from 'react-router-dom';
import type { AgentTrustMode } from '@fluid-coding/contracts';
import { useWorkspaceFiles } from '../../hooks/useWorkspaceFiles';
import { useChatSettings, type ChatSettingsController } from '../../hooks/useChatSettings';
import type { TaskComposerController } from '../../pages/now/useTaskComposer';
import { canSend, composerHint, hasProposal, sendLabel, shortcutSends, visibleTurns } from '../../pages/now/taskComposer';
import { ChatField } from '../agent/ChatField';
import { IntakeQuestionCard } from '../agent/IntakeQuestionCard';
import { Markdown } from '../agent/Markdown';
import { ProposalCard } from './ProposalCard';

interface TaskComposerProps {
  controller: TaskComposerController;
  projectName: string;
  /** Injectable for tests; the real Home passes nothing and gets the shared settings hook. */
  chat?: ChatSettingsController;
  /** The conversation is shown elsewhere (the chat view): keep the transcript and draft out of the bar. */
  inChat?: boolean;
}

/** Full-width entry point on Home: describe a task, confirm the agent's draft, create it. */
export function TaskComposer({ controller, projectName, chat, inChat = false }: TaskComposerProps) {
  const { phase, offline, draft, set, messages, error, notice } = controller;
  const questions = controller.questions ?? [];
  const proposed = hasProposal(draft, set);
  const localChat = useChatSettings();
  const activeChat = chat ?? localChat;
  const workspace = useWorkspaceFiles();
  const textarea = useRef<HTMLTextAreaElement>(null);
  const hadDraft = useRef(false);
  const sendable = canSend(controller.input, phase, offline, questions.length);
  // The intake endpoint always runs in propose mode with no attached files; keep those chips honest.
  const trust: AgentTrustMode = 'propose';

  // When the proposal leaves (created or discarded) its card unmounts: send focus back to the textarea.
  useEffect(() => {
    if (proposed) {
      hadDraft.current = true;
    } else if (hadDraft.current) {
      hadDraft.current = false;
      textarea.current?.focus();
    }
  }, [proposed]);

  const onKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (shortcutSends({
      key: event.key,
      metaKey: event.metaKey,
      ctrlKey: event.ctrlKey,
      isComposing: event.nativeEvent.isComposing,
    })) {
      event.preventDefault();
      controller.send();
    }
  };

  return (
    <section className="home-composer" aria-label="New task">
      {notice ? (
        <p className="home-composer-notice" role="status">
          {notice.text} <Link to="/tasks">Open the board</Link>
        </p>
      ) : null}
      {/* Kept mounted so the live region exists before the first message is announced. */}
      <ol className="task-intake-log home-composer-log" aria-live="polite" hidden={inChat}>
        {(inChat ? [] : visibleTurns(messages)).map((message, index) => (
          <li key={index} className={`task-intake-turn ${message.role}`}>
            <span className="task-intake-role">{message.role === 'user' ? 'You' : 'Agent'}</span>
            <Markdown source={message.content} />
          </li>
        ))}
      </ol>
      {proposed && !inChat ? (
        <ProposalCard draft={draft} set={set} busy={phase !== 'proposed'} onCreate={controller.create}
          onDiscard={controller.discard} />
      ) : null}
      {questions.length > 0 && phase !== 'asking' && !inChat ? (
        <IntakeQuestionCard questions={questions} disabled={offline}
          onSubmit={controller.answerQuestions} />
      ) : null}
      {error ? <p className="dock-notice" role="alert">{error}</p> : null}
      {activeChat.error ? <p className="dock-notice" role="alert">{activeChat.error}</p> : null}
      <ChatField
        view={{ value: controller.input, label: 'Describe a task for this project',
          placeholder: offline ? 'Needs the server: run with VITE_API_MODE=server' : 'Describe a task for this project…',
          status: offline ? 'Needs the server'
            : questions.length > 0 ? 'Answer the questions below' : composerHint(projectName),
          disabled: offline, busy: phase === 'asking', canSend: sendable,
          className: 'home-composer-bar', inputRef: textarea,
          trustDisabled: true, contextDisabled: true, sendAriaLabel: sendLabel(phase) }}
        actions={{ onChange: controller.setInput, onSubmit: controller.send, onKeyDown,
          onTrust: () => undefined, onProvider: activeChat.setProvider, onModel: activeChat.setModel }}
        controls={{ trust, settings: activeChat.settings, files: workspace.files.map((file) => file.path),
          command: activeChat.settings?.effectiveCommand ?? '' }}
        details={<span>Intake only proposes a draft; mode and context apply to coding runs in the dock.</span>}
      />
    </section>
  );
}
