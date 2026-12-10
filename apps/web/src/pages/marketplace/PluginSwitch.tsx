import { Switch } from '@/components/ui/switch';

interface PluginSwitchProps {
  id: string;
  enabled: boolean;
  disabled: boolean;
  onToggle: (id: string, enabled: boolean) => void;
}

/** The on/off switch of one plugin: a Radix switch, so the keyboard reaches it. The word beside it
 *  says the state in text as well. */
export function PluginSwitch({ id, enabled, disabled, onToggle }: PluginSwitchProps) {
  return (
    <span className="inline-flex items-center gap-2 text-sm text-muted-foreground">
      <Switch
        size="sm"
        checked={enabled}
        disabled={disabled}
        aria-label={`Enabled: ${id}`}
        onCheckedChange={(next) => onToggle(id, next)}
      />
      <span aria-hidden="true">{enabled ? 'Enabled' : 'Disabled'}</span>
    </span>
  );
}
