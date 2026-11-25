import { Panel } from '../Panel';

interface ChatFormProps {
  value: string;
  busy: boolean;
  onChange(text: string): void;
  onSend(): void;
}

export function ChatForm({ value, busy, onChange, onSend }: ChatFormProps) {
  return (
    <Panel title="Chat setup" subtitle="one sentence is enough to propose a project">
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
          The path from chat is untrusted text. A deterministic scan proposes the setup; you review
          and apply it explicitly.
        </p>
      </form>
    </Panel>
  );
}
