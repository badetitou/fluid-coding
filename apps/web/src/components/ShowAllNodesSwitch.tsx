import { useId } from 'react';
import { Label } from '@/components/ui/label';
import { Switch } from '@/components/ui/switch';

interface ShowAllNodesSwitchProps {
  checked: boolean;
  disabled: boolean;
  /** A failed save, shown beside the switch so the refusal is not silent. */
  error: string | null;
  onChange: (next: boolean) => void;
}

/** The project's Show all nodes switch: on draws every entity, off keeps the Structure cap. */
export function ShowAllNodesSwitch({ checked, disabled, error, onChange }: ShowAllNodesSwitchProps) {
  const id = useId();
  return (
    <div className="inline-flex flex-wrap items-center gap-2 text-sm">
      <Switch id={id} size="sm" checked={checked} disabled={disabled} onCheckedChange={onChange} />
      <Label htmlFor={id}>Show all nodes</Label>
      {error ? <span role="alert" className="text-destructive">{error}</span> : null}
    </div>
  );
}
