interface PluginSwitchProps {
  id: string;
  enabled: boolean;
  disabled: boolean;
  onToggle: (id: string, enabled: boolean) => void;
}

/** The on/off switch of one plugin: a native button, so the keyboard reaches it. */
export function PluginSwitch({ id, enabled, disabled, onToggle }: PluginSwitchProps) {
  return (
    <button
      type="button"
      role="switch"
      className="plugin-switch"
      aria-checked={enabled}
      aria-label={`Enabled: ${id}`}
      disabled={disabled}
      onClick={() => onToggle(id, !enabled)}
    >
      <span className="plugin-switch-track" aria-hidden="true" />
      <span>{enabled ? 'Enabled' : 'Disabled'}</span>
    </button>
  );
}
