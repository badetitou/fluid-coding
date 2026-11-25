import { Panel } from '../Panel';

interface ChatFormProps {
  value: string;
  busy: boolean;
  onChange(text: string): void;
  onSend(): void;
}

export function ChatForm({ value, busy, onChange, onSend }: ChatFormProps) {
  return (
    <Panel title="Refine by chat" subtitle="one sentence about the detected project is enough">
      <form
        className="run-form"
        onSubmit={(event) => {
          event.preventDefault();
          onSend();
        }}
      >
        <label className="field">
          What should fluid-coding work on?
          <textarea
            className="task-body-input"
            value={value}
            placeholder="I want to work on project X at ~/dev/x"
            onChange={(event) => onChange(event.target.value)}
          />
        </label>
        <button type="submit" className="btn btn-primary" disabled={busy}>
          {busy ? 'Proposing…' : 'Propose from chat'}
        </button>
        <p className="panel-note">
          The path comes from the detected local project, not from this text. Chat only refines the
          proposal; the deterministic scan stays the source of truth and you apply explicitly.
        </p>
      </form>
    </Panel>
  );
}
