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
            placeholder="Set up https://github.com/owner/repo.git as a Pharo project"
            onChange={(event) => onChange(event.target.value)}
          />
        </label>
        <button type="submit" className="btn btn-primary" disabled={busy}>
          {busy ? 'Proposing…' : 'Propose from chat'}
        </button>
        <p className="panel-note">
          A GitHub URL proposes a remote Pharo project; a folder path is scanned locally. Nothing is
          written until you click Create project.
        </p>
      </form>
    </Panel>
  );
}
