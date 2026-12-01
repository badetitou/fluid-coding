import type { GeneralSettingsView } from '@fluid-coding/contracts';

export const AGENT_NAME = 'Fluid Agent';

/** "Fluid Agent · Claude": the provider label shown above each reply; just the name before settings load. */
export function agentLabel(settings: GeneralSettingsView | null): string {
  const provider = settings?.providers.find((item) => item.id === settings.selected);
  return provider ? `${AGENT_NAME} · ${provider.label}` : AGENT_NAME;
}

/** matchMedia is missing in some embedded webviews and test runners: treat that as "no preference". */
export function prefersReducedMotion(): boolean {
  return typeof window !== 'undefined' && typeof window.matchMedia === 'function'
    && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}

/**
 * Where focus goes when the panel closes: the control that asked for it if it is still on the page,
 * else the panel toggle. Focus is only moved when it was lost (the closed panel held it).
 */
export function focusAfterClose<T extends { isConnected: boolean }>(
  focusLost: boolean,
  opener: T | null,
  toggle: T | null,
): T | null {
  if (!focusLost) return null;
  return opener?.isConnected ? opener : toggle;
}
