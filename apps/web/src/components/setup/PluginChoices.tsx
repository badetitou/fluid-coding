import type { PluginManifest, SetupPluginChoice } from '@fluid-coding/contracts';

interface PluginChoicesProps {
  choices: SetupPluginChoice[];
  plugins: readonly PluginManifest[];
  onToggle(pluginId: string): void;
}

export function PluginChoices({ choices, plugins, onToggle }: PluginChoicesProps) {
  if (!choices.length) {
    return <p className="panel-note">No plugins were proposed for this project.</p>;
  }
  const labels = new Map(plugins.map((plugin) => [plugin.id, plugin.label]));
  return (
    <ul className="language-list">
      {choices.map((choice) => (
        <li key={choice.id} className="language-row">
          <label className="language-name">
            <input
              type="checkbox"
              checked={choice.enabled}
              onChange={() => onToggle(choice.id)}
              aria-label={`Enable ${labels.get(choice.id) ?? choice.id}`}
            />
            <strong>{labels.get(choice.id) ?? choice.id}</strong>
            <code>{choice.id}</code>
          </label>
          <span className="panel-note">{choice.reason || 'No reason supplied.'}</span>
        </li>
      ))}
    </ul>
  );
}
