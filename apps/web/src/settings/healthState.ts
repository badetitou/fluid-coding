import type { ApiMode } from '../api/client';
import { parseHealth, type HealthSnapshot } from '../app/health';
import type { PillTone } from '../components/Pill';
import { serviceLabel, sourceLabel } from '../layout/statusModel';

/** Health of the settings header. A demo has no server, so it is never "connected". */
export type SettingsHealthState =
  | { kind: 'mock' }
  | { kind: 'loading' }
  | { kind: 'error'; message: string }
  | { kind: 'ready'; health: HealthSnapshot };

export interface SettingsHealthPill {
  label: string;
  tone: PillTone;
  title: string;
}

export function initialSettingsHealth(mode: ApiMode): SettingsHealthState {
  return mode === 'mock' ? { kind: 'mock' } : { kind: 'loading' };
}

/** Validates a raw `/api/health` body without inventing a workspace source. */
export function settingsHealthFromResponse(raw: unknown): SettingsHealthState {
  const health = parseHealth(raw);
  return health
    ? { kind: 'ready', health }
    : { kind: 'error', message: '/health response is not recognized' };
}

/** One honest label for the header; no connection is claimed without a health response. */
export function settingsHealthPill(
  state: SettingsHealthState,
  mode: ApiMode,
): SettingsHealthPill {
  switch (state.kind) {
    case 'mock':
      return {
        label: 'demo fixtures',
        tone: 'warn',
        title: 'Local demo mode: no server is connected; data comes from fixtures.',
      };
    case 'loading':
      return {
        label: 'checking /api/health…',
        tone: 'muted',
        title: 'Waiting for the fluid-server health response.',
      };
    case 'error':
      return {
        label: 'health unavailable',
        tone: 'danger',
        title: `Could not read /api/health: ${state.message}`,
      };
    case 'ready': {
      const source = state.health.dataSource === 'real' ? 'real' : 'demo';
      return {
        label: `${serviceLabel(state.health, mode)} · ${sourceLabel(source, mode)}`,
        tone: source === 'real' ? 'good' : 'warn',
        title: `from /api/health · dataSource ${state.health.dataSource} · project ${state.health.projectId ?? 'none configured'}`,
      };
    }
  }
}
