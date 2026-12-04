import type { AgentChoice } from '@fluid-coding/contracts';

export interface AgentOption {
  id: string;
  label: string;
}

/**
 * The options of an agent picker: the registry's bound agents, preceded by a placeholder while no
 * default is chosen, or by the saved default when the registry no longer lists it (an uninstalled
 * plugin), so the select never shows an agent that is not the one that will run.
 */
export function agentOptions(
  agents: readonly AgentChoice[],
  defaultAgent: string | null,
): AgentOption[] {
  const listed = agents.map(({ id, label }) => ({ id, label }));
  if (defaultAgent === null) return [{ id: '', label: 'Choose an agent' }, ...listed];
  if (agents.some((agent) => agent.id === defaultAgent)) return listed;
  return [{ id: defaultAgent, label: `${defaultAgent} (not available)` }, ...listed];
}
