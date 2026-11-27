import { useCallback, useRef, useState } from 'react';
import type { ChatSession, TaskIntakeDraft, TaskIntakeMessage } from '@fluid-coding/contracts';
import { api } from '../api/tasks';
import { appendTurn } from '../lib/taskIntake';
import { usePendingTurnPolling } from '../hooks/usePendingTurnPolling';

interface TaskIntakeChatProps {
  onDraft: (draft: TaskIntakeDraft) => void;
}

// The user explains the goal; the Fluid Agent asks follow-ups and proposes a draft. Nothing is
// created here: the draft is handed to the create form, which the user reviews and submits.
export function TaskIntakeChat({ onDraft }: TaskIntakeChatProps) {
  const [messages, setMessages] = useState<TaskIntakeMessage[]>([]);
  const [input, setInput] = useState('');
  const [pending, setPending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [conversationId, setConversationId] = useState<string | null>(null);
  // The conversation the first message started: every follow-up continues it, so its turns stay together.
  const [threadId, setThreadId] = useState<string | null>(null);
  const draftHandler = useRef(onDraft);
  draftHandler.current = onDraft;

  // The form only needs the final answer; the shared hook still follows the same durable run.
  const showProgress = useCallback((_session: ChatSession) => undefined, []);
  const settle = useCallback(async (session: ChatSession) => {
    setConversationId(null);
    try {
      const reply = await api.intakeResult(session.id);
      setMessages((current) => appendTurn(current, { role: 'assistant', content: reply.reply }));
      if (reply.draft) draftHandler.current(reply.draft);
      // The Board form takes one issue; a proposed set is created from Home, so it is never dropped silently.
      if (reply.set) setError('The agent proposed several linked issues: create them from Home.');
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'the intake failed');
    } finally {
      setPending(false);
    }
  }, []);
  const failed = useCallback((message: string) => {
    setConversationId(null);
    setError(message);
    setPending(false);
  }, []);
  usePendingTurnPolling({
    conversationId,
    pending: pending && !!conversationId,
    onProgress: showProgress,
    onSettled: settle,
    onError: failed,
  });

  async function send() {
    const content = input.trim();
    if (!content || pending) return;
    const next = appendTurn(messages, { role: 'user', content });
    setMessages(next);
    setInput('');
    setPending(true);
    setError(null);
    try {
      const started = await api.intakeTask(next, threadId ?? undefined);
      setThreadId(started.conversationId);
      setConversationId(started.conversationId);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'the intake failed');
      setPending(false);
    }
  }

  return (
    <section className="task-intake" aria-label="Explain the issue to the agent">
      <ol className="task-intake-log">
        {messages.map((message, index) => (
          <li key={index} className={`task-intake-turn ${message.role}`}>
            <span className="task-intake-role">{message.role === 'user' ? 'You' : 'Agent'}</span>
            <p>{message.content}</p>
          </li>
        ))}
      </ol>
      {error ? <p className="dock-notice">{error}</p> : null}
      <label className="field">
        <span>Explain what you want to do</span>
        <textarea
          className="task-body-input"
          value={input}
          onChange={(event) => setInput(event.target.value)}
          rows={3}
        />
      </label>
      <div className="panel-actions">
        <button
          type="button"
          className="btn btn-primary btn-small"
          disabled={pending || !input.trim()}
          onClick={() => void send()}
        >
          {pending ? 'Thinking…' : 'Send'}
        </button>
      </div>
    </section>
  );
}
