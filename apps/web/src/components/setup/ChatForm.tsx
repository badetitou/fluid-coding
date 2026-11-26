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
          If your description names a folder, the proposal switches to that folder and the scan
          reads it. Nothing is written until you click Create project.
        </p>
      </form>
    </Panel>
  );
}
