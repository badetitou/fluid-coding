import { useState } from 'react';
import type { TaskIntakeDraft, TaskIntakeMessage } from '@fluid-coding/contracts';
import { api } from '../api/tasks';
import { appendTurn } from '../lib/taskIntake';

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

  async function send() {
    const content = input.trim();
    if (!content || pending) return;
    const next = appendTurn(messages, { role: 'user', content });
    setMessages(next);
    setInput('');
    setPending(true);
    setError(null);
    try {
      const reply = await api.intakeTask(next);
      setMessages((current) => appendTurn(current, { role: 'assistant', content: reply.reply }));
      if (reply.draft) onDraft(reply.draft);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'the intake failed');
    } finally {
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
