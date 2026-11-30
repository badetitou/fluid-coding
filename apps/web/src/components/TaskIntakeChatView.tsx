import type { TaskIntakeMessage, TaskIntakeQuestion } from '@fluid-coding/contracts';
import { IntakeQuestionCard } from './agent/IntakeQuestionCard';
import { Markdown } from './agent/Markdown';

interface TaskIntakeChatViewProps {
  messages: TaskIntakeMessage[];
  questions: TaskIntakeQuestion[];
  input: string;
  pending: boolean;
  error: string | null;
  onInput(value: string): void;
  onSend(): void;
  onAnswer(answer: string): void;
}

/** Board form view: a plain text field until the agent asks contract questions (#111). */
export function TaskIntakeChatView({
  messages, questions, input, pending, error, onInput, onSend, onAnswer,
}: TaskIntakeChatViewProps) {
  const blocked = questions.length > 0;
  return (
    <section className="task-intake" aria-label="Explain the issue to the agent">
      <ol className="task-intake-log">
        {messages.map((message, index) => (
          <li key={index} className={`task-intake-turn ${message.role}`}>
            <span className="task-intake-role">{message.role === 'user' ? 'You' : 'Agent'}</span>
            <Markdown source={message.content} />
          </li>
        ))}
      </ol>
      {questions.length > 0 ? (
        <IntakeQuestionCard questions={questions} disabled={pending} onSubmit={onAnswer} />
      ) : null}
      {error ? <p className="dock-notice">{error}</p> : null}
      <label className="field">
        <span>Explain what you want to do</span>
        <textarea
          className="task-body-input"
          value={input}
          disabled={blocked}
          onChange={(event) => onInput(event.target.value)}
          rows={3}
        />
      </label>
      <div className="panel-actions">
        <button
          type="button"
          className="btn btn-primary btn-small"
          disabled={pending || blocked || !input.trim()}
          onClick={onSend}
        >
          {pending ? 'Thinking…' : 'Send'}
        </button>
      </div>
    </section>
  );
}
