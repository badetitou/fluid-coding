import type { AgentChoice } from '@fluid-coding/contracts';
import { Panel } from '../components/Panel';
import { Pill } from '../components/Pill';
import { agentOptions } from './agentOptions';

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
      <div className="setting-row">
        <label htmlFor="default-agent">Default agent</label>
        <select
          id="default-agent"
          value={value ?? ''}
          disabled={agents.length === 0}
          onChange={(event) => onChange(event.target.value)}
        >
          {options.map((option) => (
            <option key={option.id} value={option.id} disabled={option.id === ''}>
              {option.label}
            </option>
          ))}
        </select>
      </div>
      <p className="settings-note">
        The default agent runs start work, task intake and review comments. Install more agents
        from the plugin marketplace.
      </p>
    </Panel>
  );
}
