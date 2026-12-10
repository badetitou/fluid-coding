import { Loader2 } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Panel } from '../Panel';
import { Note } from './Field';

interface ApplyBarProps {
  canApply: boolean;
  applying: boolean;
  reason?: string;
  onApply(): void;
}

export function ApplyBar({ canApply, applying, reason, onApply }: ApplyBarProps) {
  return (
    <Panel as="section" className="setup-apply">
      <div className="flex flex-wrap items-center gap-2" role="group" aria-label="Apply setup">
        <Button type="button" disabled={!canApply || applying} aria-busy={applying} onClick={onApply}>
          {applying ? <Loader2 className="animate-spin motion-reduce:animate-none" aria-hidden="true" /> : null}
          {applying ? 'Creating…' : 'Create project'}
        </Button>
        <Note className="min-w-0 flex-1 basis-60">
          {reason ?? 'Writes .fluid-coding/project.json, then updates the index.'}
        </Note>
      </div>
    </Panel>
  );
}
