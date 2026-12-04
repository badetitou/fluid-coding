import type { ForgeKind, ForgeProviderView } from '@fluid-coding/contracts';
import { Panel } from '../components/Panel';
import { forgeOptions, forgePickerRows } from './forgeChoices';

interface ForgePluginPickerProps {
  choices: readonly ForgeProviderView[];
  onChange(provider: ForgeKind, pluginId: string): void;
}

const PROVIDER_LABEL: Record<ForgeKind, string> = { github: 'GitHub', gitlab: 'GitLab' };

/**
 * Picks the Forge plugin that serves each provider's accounts. A provider appears only when more
 * than one plugin serves it; the built-in stays the default.
 */
export function ForgePluginPicker({ choices, onChange }: ForgePluginPickerProps) {
  const rows = forgePickerRows(choices);
  if (rows.length === 0) return null;
  return (
    <Panel title="Forge plugins" subtitle="machine-level · accounts and tokens stay in fluid">
      {rows.map((choice) => {
        const id = `forge-plugin-${choice.provider}`;
        return (
          <div className="setting-row" key={choice.provider}>
            <label htmlFor={id}>Forge plugin for {PROVIDER_LABEL[choice.provider]}</label>
            <select
              id={id}
              value={choice.selected}
              onChange={(event) => onChange(choice.provider, event.target.value)}
            >
              {forgeOptions(choice).map((option) => (
                <option key={option.id} value={option.id}>
                  {option.label}
                </option>
              ))}
            </select>
            {choice.error ? (
              <p className="task-error" role="alert">
                {choice.error}
              </p>
            ) : null}
          </div>
        );
      })}
      <p className="settings-note">
        An installed Forge plugin that declares a provider can serve its accounts. Each call lends
        it one account&apos;s token; it never reads the token store.
      </p>
    </Panel>
  );
}
