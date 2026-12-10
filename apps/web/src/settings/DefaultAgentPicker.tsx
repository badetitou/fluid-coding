import type { AgentChoice } from '@fluid-coding/contracts';
import { Panel } from '../components/Panel';
import { Pill } from '../components/Pill';
import { Label } from '@/components/ui/label';
import { agentOptions } from './agentOptions';
import { OptionSelect, SettingRow, SettingsNote } from './parts';

interface DefaultAgentPickerProps {
  agents: readonly AgentChoice[];
  value: string | null;
  /** The command the default agent spawns, shown next to the title. */
  command: string;
  onChange(agentId: string): void;
}

/** Picks the agent that runs when none is named. The list is the registry's bound agents. */
export function DefaultAgentPicker({ agents, value, command, onChange }: DefaultAgentPickerProps) {
  const options = agentOptions(agents, value);
  return (
    <Panel
      title="Agent"
      subtitle="machine-level · agents come from the plugin registry"
      actions={<Pill tone="accent">{command}</Pill>}
    >
      <SettingRow>
        <Label htmlFor="default-agent" className="text-sm font-normal">Default agent</Label>
        <OptionSelect
          id="default-agent"
          value={value}
          options={options}
          disabled={agents.length === 0}
          onChange={onChange}
        />
      </SettingRow>
      <SettingsNote>
        The default agent runs start work, task intake and review comments. Install more agents
        from the plugin marketplace.
      </SettingsNote>
    </Panel>
  );
}
