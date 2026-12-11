import { useId, useState } from 'react';
import type { Orchestration, Task } from '@fluid-coding/contracts';
import { orchestrationOf, saveOrchestration, toggledOrchestration } from '../lib/orchestration';
import { Label } from './ui/label';
import { Switch } from './ui/switch';

interface ViewProps {
  checked: boolean;
  pending: boolean;
  error: string | null;
  onChange: () => void;
}

/** The switch, its label, the saving hint and a failed save shown beside it. */
export function OrchestrationSwitchView({ checked, pending, error, onChange }: ViewProps) {
  const id = useId();
  return (
    <div className="grid min-w-0 gap-1" data-slot="orchestration">
      <div className="flex min-w-0 items-center gap-2 text-sm">
        <Switch id={id} size="sm" checked={checked} disabled={pending} aria-busy={pending} onCheckedChange={onChange} />
        <Label htmlFor={id} className="min-w-0 font-normal [overflow-wrap:anywhere]">
          Run sub-tasks one by one
        </Label>
        {pending ? <span className="text-xs text-muted-foreground">Saving…</span> : null}
      </div>
      {error ? (
        <p role="alert" className="text-xs text-destructive [overflow-wrap:anywhere]">
          {error}
        </p>
      ) : null}
    </div>
  );
}

interface OrchestrationSwitchProps {
  task: Task;
  onSave: (key: string, value: Orchestration) => Promise<void>;
}

/** A parent card's switch. The server owns the chain; this only saves the setting. */
export function OrchestrationSwitch({ task, onSave }: OrchestrationSwitchProps) {
  const [pending, setPending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const change = async () => {
    setPending(true);
    setError(null);
    setError(await saveOrchestration(() => onSave(task.key, toggledOrchestration(task.orchestration))));
    setPending(false);
  };
  return (
    <OrchestrationSwitchView
      checked={orchestrationOf(task.orchestration) === 'stacked'}
      pending={pending}
      error={error}
      onChange={() => void change()}
    />
  );
}
