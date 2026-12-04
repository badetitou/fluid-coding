import type { GeneralSettingsView } from '@fluid-coding/contracts';

export interface AgentIdentity {
  /** The provider behind the default agent; null for an installed agent. */
  id: string | null;
  /** The default agent's id in the registry. */
  agentId: string | null;
  label: string;
  command: string;
  configured: boolean;
}

/** Pure view of the default agent. The server owns the actual selection. */
export function displayAgent(agent: string | undefined, identity: AgentIdentity): string {
  if (!agent || agent === identity.agentId || agent === identity.id) return identity.label;
  return agent;
}

export function agentIdentity(settings: GeneralSettingsView | null): AgentIdentity {
  if (!settings) {
    return { id: null, agentId: null, label: 'Loading agent…', command: '', configured: false };
  }
  if (!settings.defaultAgent) {
    return { id: null, agentId: null, label: 'No agent selected', command: '', configured: false };
  }
  const provider = settings.providers.find((item) => item.id === settings.selected);
  const agent = settings.agents.find((item) => item.id === settings.defaultAgent);
  return {
    id: settings.selected,
    agentId: settings.defaultAgent,
    label: provider?.label ?? agent?.label ?? settings.defaultAgent,
    command: settings.effectiveCommand,
    configured: true,
  };
}
