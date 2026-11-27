import { agentTrustModeSchema, type AgentTrustMode } from '@fluid-coding/contracts';

// Per-viewer preference for the agent chat's mode (propose, edit or auto). Not repository state.
// Every storage access can throw (private window, blocked site data), so each one is guarded.

export const AGENT_TRUST_KEY = 'fluid.agent.trust';
export const DEFAULT_AGENT_TRUST: AgentTrustMode = 'auto';

export type TrustStorage = Pick<Storage, 'getItem' | 'setItem'>;

/** The browser's localStorage, or null when it is missing or inaccessible. */
export function defaultTrustStorage(): TrustStorage | null {
  try {
    return typeof window === 'undefined' ? null : window.localStorage;
  } catch (error) {
    console.warn('fluid: localStorage is not accessible', error);
    return null;
  }
}

/** The mode last chosen in this browser; Auto when nothing valid is stored or storage fails. */
export function readAgentTrust(storage: TrustStorage | null | undefined): AgentTrustMode {
  if (!storage) return DEFAULT_AGENT_TRUST;
  try {
    const parsed = agentTrustModeSchema.safeParse(storage.getItem(AGENT_TRUST_KEY));
    return parsed.success ? parsed.data : DEFAULT_AGENT_TRUST;
  } catch (error) {
    console.warn('fluid: could not read the agent mode preference', error);
    return DEFAULT_AGENT_TRUST;
  }
}

/** Persists the chosen mode. A failed write only loses the preference; the chat keeps working. */
export function writeAgentTrust(storage: TrustStorage | null | undefined, value: AgentTrustMode): void {
  if (!storage) return;
  try {
    storage.setItem(AGENT_TRUST_KEY, value);
  } catch (error) {
    console.warn('fluid: could not save the agent mode preference', error);
  }
}
