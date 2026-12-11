import type { ForgeKind, ForgeProviderView } from '@fluid-coding/contracts';
import { Panel } from '../components/Panel';
import { forgeOptions, forgePickerRows } from './forgeChoices';
import { OptionSelect, SettingLabel, SettingRow, SettingRows, SettingsError } from './parts';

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
    <Panel title="Plugins">
      <SettingRows>
        {rows.map((choice) => {
          const id = `forge-plugin-${choice.provider}`;
          return (
            <div key={choice.provider}>
              <SettingRow>
                <SettingLabel
                  label={`Forge plugin for ${PROVIDER_LABEL[choice.provider]}`}
                  description="Serves this provider's accounts; tokens stay in fluid."
                  htmlFor={id}
                />
                <OptionSelect
                  id={id}
                  value={choice.selected}
                  options={forgeOptions(choice)}
                  onChange={(pluginId) => onChange(choice.provider, pluginId)}
                />
              </SettingRow>
              {choice.error ? <SettingsError>{choice.error}</SettingsError> : null}
            </div>
          );
        })}
      </SettingRows>
    </Panel>
  );
}
