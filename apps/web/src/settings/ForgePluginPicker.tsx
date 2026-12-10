import type { ForgeKind, ForgeProviderView } from '@fluid-coding/contracts';
import { Panel } from '../components/Panel';
import { Label } from '@/components/ui/label';
import { forgeOptions, forgePickerRows } from './forgeChoices';
import { OptionSelect, SettingRow, SettingsError, SettingsNote } from './parts';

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
          <div key={choice.provider}>
            <SettingRow>
              <Label htmlFor={id} className="text-sm font-normal">
                Forge plugin for {PROVIDER_LABEL[choice.provider]}
              </Label>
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
      <SettingsNote>
        An installed Forge plugin that declares a provider can serve its accounts. Each call lends
        it one account&apos;s token; it never reads the token store.
      </SettingsNote>
    </Panel>
  );
}
