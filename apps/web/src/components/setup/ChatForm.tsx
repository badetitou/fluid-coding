import { Loader2 } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Textarea } from '@/components/ui/textarea';
import { Panel } from '../Panel';
import { Field, Note } from './Field';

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
        className="grid gap-3"
        aria-busy={busy}
        onSubmit={(event) => {
          event.preventDefault();
          onSend();
        }}
      >
        <Field label="What should fluid-coding work on?">
          <Textarea
            className="min-h-20"
            value={value}
            placeholder="Set up https://github.com/owner/repo.git as a Pharo project"
            onChange={(event) => onChange(event.target.value)}
          />
        </Field>
        <Button type="submit" className="justify-self-start" disabled={busy}>
          {busy ? <Loader2 className="animate-spin motion-reduce:animate-none" aria-hidden="true" /> : null}
          {busy ? 'Proposing…' : 'Propose from chat'}
        </Button>
        <Note>
          A GitHub URL proposes a remote Pharo project; a folder path is scanned locally. Nothing is
          written until you click Create project.
        </Note>
      </form>
    </Panel>
  );
}
