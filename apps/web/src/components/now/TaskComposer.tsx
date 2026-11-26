import { useEffect, useRef, type KeyboardEvent } from 'react';
import { Link } from 'react-router-dom';
import type { TaskComposerController } from '../../pages/now/useTaskComposer';
import { canSend, composerHint, sendLabel, shortcutSends, visibleTurns } from '../../pages/now/taskComposer';
import { TaskDraftCard } from './TaskDraftCard';

interface TaskComposerProps {
  controller: TaskComposerController;
  projectName: string;
}

/** Full-width entry point on Home: describe a task, confirm the agent's draft, create it. */
export function TaskComposer({ controller, projectName }: TaskComposerProps) {
  const { phase, offline, draft, messages, error, notice } = controller;
  const textarea = useRef<HTMLTextAreaElement>(null);
  const hadDraft = useRef(false);
  const sendable = canSend(controller.input, phase, offline);

  // When the draft leaves (created or discarded) its card unmounts: send focus back to the textarea.
  useEffect(() => {
    if (draft) {
      hadDraft.current = true;
    } else if (hadDraft.current) {
      hadDraft.current = false;
      textarea.current?.focus();
    }
  }, [draft]);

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
      <ol className="task-intake-log home-composer-log" aria-live="polite">
        {visibleTurns(messages).map((message, index) => (
          <li key={index} className={`task-intake-turn ${message.role}`}>
            <span className="task-intake-role">{message.role === 'user' ? 'You' : 'Agent'}</span>
            <p>{message.content}</p>
          </li>
        ))}
      </ol>
      {draft ? (
        <TaskDraftCard draft={draft} busy={phase !== 'proposed'} onCreate={controller.create}
          onDiscard={controller.discard} />
      ) : null}
      {error ? <p className="dock-notice" role="alert">{error}</p> : null}
      <form className="agent-composer home-composer-bar"
        onSubmit={(event) => { event.preventDefault(); controller.send(); }}>
        <textarea ref={textarea} aria-label="Describe a task for this project" rows={2}
          value={controller.input} disabled={offline}
          onChange={(event) => controller.setInput(event.target.value)} onKeyDown={onKeyDown}
          placeholder={offline ? 'Needs the server: run with VITE_API_MODE=server' : 'Describe a task for this project…'} />
        <div className="composer-actions">
          <span className="composer-status">{offline ? 'Needs the server' : composerHint(projectName)}</span>
          <button type="submit" className="send-button" disabled={!sendable}
            aria-label={sendLabel(phase)} title="Send (⌘ Enter)">
            {phase === 'asking' ? '•••' : '↑'}
          </button>
        </div>
      </form>
    </section>
  );
}
