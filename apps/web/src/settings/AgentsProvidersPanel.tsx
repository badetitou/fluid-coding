import type { AgentChoice, LlmProvider } from '@fluid-coding/contracts';
import {
  Table, TableBody, TableHead, TableHeader, TableRow,
} from '@/components/ui/table';
import { Panel } from '../components/Panel';
import { DefaultAgentPicker } from './DefaultAgentPicker';
import { LlmProviderRow } from './LlmProviderRow';
import { SettingRows } from './parts';

interface AgentsProvidersPanelProps {
  agents: readonly AgentChoice[];
  defaultAgent: string | null;
  command: string;
  providers: readonly LlmProvider[];
  drafts: Readonly<Record<string, string>>;
  onSelect(agentId: string): void;
  onCommand(providerId: string, value: string): void;
}

/** The default agent and the machine-level LLM provider commands, in one card. */
export function AgentsProvidersPanel(props: AgentsProvidersPanelProps) {
  return (
    <Panel title="Agents and providers" subtitle="Overrides are stored outside the project.">
      <SettingRows>
        <DefaultAgentPicker
          agents={props.agents}
          value={props.defaultAgent}
          command={props.command}
          onChange={props.onSelect}
        />
      </SettingRows>
      <Table className="mt-2" aria-label="LLM providers">
        <TableHeader>
          <TableRow>
            <TableHead>Provider</TableHead>
            <TableHead>Command</TableHead>
            <TableHead className="text-right">Status</TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          {props.providers.map((provider) => (
            <LlmProviderRow
              key={provider.id}
              provider={provider}
              command={props.drafts[provider.id] ?? provider.command}
              onCommand={(value) => props.onCommand(provider.id, value)}
            />
          ))}
        </TableBody>
      </Table>
    </Panel>
  );
}
