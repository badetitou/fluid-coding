import type { GeneralSettingsView } from '@fluid-coding/contracts';

export interface AgentIdentity {
  id: string | null;
  label: string;
  command: string;
  configured: boolean;
}

/** Pure view of the provider behind the Fluid Agent. The server owns the actual selection. */
export function displayAgent(agent: string | undefined, identity: AgentIdentity): string {
  if (!agent || agent === 'fluid' || agent === identity.id) return identity.label;
  return agent;
}

export function agentIdentity(settings: GeneralSettingsView | null): AgentIdentity {
  if (!settings) {
    return { id: null, label: 'Loading provider…', command: '', configured: false };
  }
  if (!settings.selected) {
    return { id: null, label: 'No provider selected', command: '', configured: false };
  }
  const provider = settings.providers.find((item) => item.id === settings.selected);
  return {
    id: settings.selected,
    label: provider?.label ?? settings.selected,
    command: settings.effectiveCommand,
    configured: true,
  };
}
