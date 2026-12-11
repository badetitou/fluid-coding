import type { AgentChoice } from '@fluid-coding/contracts';
import { Pill } from '../components/Pill';
import { agentOptions } from './agentOptions';
import { OptionSelect, SettingLabel, SettingRow } from './parts';

interface DefaultAgentPickerProps {
  agents: readonly AgentChoice[];
  value: string | null;
  /** The command the default agent spawns, shown next to the select. */
  command: string;
  onChange(agentId: string): void;
}

/** Picks the agent that runs when none is named. The list is the registry's bound agents. */
export function DefaultAgentPicker({ agents, value, command, onChange }: DefaultAgentPickerProps) {
  const options = agentOptions(agents, value);
  return (
    <SettingRow>
      <SettingLabel
        label="Default agent"
        description="Runs start work, task intake and review comments."
        htmlFor="default-agent"
      />
      <span className="flex min-w-0 flex-wrap items-center gap-2">
        <Pill tone="accent" title="Command the default agent spawns">{command}</Pill>
        <OptionSelect
          id="default-agent"
          value={value}
          options={options}
          disabled={agents.length === 0}
          onChange={onChange}
        />
      </span>
    </SettingRow>
  );
}
