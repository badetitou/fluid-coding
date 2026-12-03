import type {
  ForgeAccountResponse,
  ForgeKind,
  GeneralSettingsView,
  PluginManifest,
} from '@fluid-coding/contracts';
import type { Session } from '../../mock/data';

/**
 * Pure presentation facts derived from validated server responses. Nothing here probes a CLI, an
 * image or a network host: a fact is only what the server manifest or settings view asserted.
 */
export type ProviderGroup = 'agents' | 'llm';

export interface ProviderFact {
  id: string;
  label: string;
  kind: string;
  group: ProviderGroup;
  detail: string;
  meta: string[];
  selected: boolean;
}

export interface ForgeFact {
  kind: ForgeKind;
  label: string;
  username: string;
  authMethod: string;
}

const joinOr = (values: readonly string[], empty: string): string =>
  values.length ? values.join(', ') : empty;

/** Agent manifests from GET /api/agents/plugins. */
export function agentFacts(manifests: readonly PluginManifest[]): ProviderFact[] {
  return manifests.map((manifest) => ({
    id: manifest.id,
    label: manifest.label,
    kind: manifest.kind,
    group: 'agents',
    detail: [
      `v${manifest.version}`,
      `${manifest.runtime}/${manifest.host}`,
      manifest.entry ? `entry ${manifest.entry}` : '',
    ]
      .filter(Boolean)
      .join(' · '),
    meta: [
      `capabilities: ${joinOr(manifest.capabilities, 'none declared')}`,
      `permissions: ${joinOr(manifest.permissions, 'none declared')}`,
      `slots: ${joinOr(manifest.slots, 'none')}`,
      `contract v${manifest.contractVersion}`,
    ],
    selected: false,
  }));
}

/** Machine-level LLM providers from GET /api/settings/general; no model names are invented. */
export function llmFacts(view: GeneralSettingsView | null): ProviderFact[] {
  if (!view) return [];
  return view.providers.map((provider) => ({
    id: provider.id,
    label: provider.label,
    kind: 'llm provider',
    group: 'llm',
    detail: provider.detected ? 'Detected on this machine' : 'Not found on this machine',
    meta: [
      `source: ${provider.source}`,
      provider.path ? `path: ${provider.path}` : 'no path recorded',
    ],
    selected: provider.id === view.selected,
  }));
}

/** Connected forge accounts from POST /api/forge: tokens never reach the client. */
export function forgeFacts(accounts: readonly ForgeAccountResponse[]): ForgeFact[] {
  return accounts.map((account) => ({
    kind: account.kind,
    label: account.label,
    username: account.username,
    authMethod: account.authMethod,
  }));
}

export function activeSessionCount(sessions: readonly Session[]): number {
  return sessions.filter((session) => session.status !== 'idle').length;
}

export function detectedProviderCount(view: GeneralSettingsView | null): number {
  return view?.providers.filter((provider) => provider.detected).length ?? 0;
}

/** The recorded sessions minus the ones already forgotten in this view. */
export function visibleSessions<T extends { id: string }>(
  sessions: readonly T[],
  removed: ReadonlySet<string>,
): T[] {
  return sessions.filter((session) => !removed.has(session.id));
}
