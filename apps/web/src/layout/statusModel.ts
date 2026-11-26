import { apiMode, type ApiMode } from '../api/client';
import type { HealthSnapshot } from '../app/health';
import type { WorkspaceSource } from '../data/workspace';

export interface StatusFact {
  label: string;
  value: string;
}

export interface StatusInput {
  health: HealthSnapshot | null;
  generation: string;
  source: WorkspaceSource;
  mode: ApiMode;
}

/** The server reports the status; a demo has no server to be online or offline. */
export function dotClass(health: HealthSnapshot | null): string {
  return health?.status === 'ok' ? 'is-online' : 'is-offline';
}

export function serviceLabel(health: HealthSnapshot | null, mode: ApiMode): string {
  // Mock copy is dev-only. Checking the build-time constant too lets Vite fold it out of
  // production bundles, even though mode is a runtime parameter (see scripts/build-app.sh).
  if (!health) {
    return apiMode === 'mock' && mode === 'mock'
      ? 'no server · local demo'
      : 'waiting for fluid-server';
  }
  return `${health.service} · ${health.status}`;
}

export function sourceLabel(source: WorkspaceSource, mode: ApiMode): string {
  if (apiMode === 'mock' && mode === 'mock') return 'local demo';
  return source === 'real' ? 'real project' : 'demo project';
}

export function warningLabel(count: number): string {
  return count === 1 ? 'index warning · 1' : `index warnings · ${count}`;
}

/** An open status panel closes when the pointer lands outside it, not when clicking inside. */
export function shouldClosePanel(open: boolean, pointerInsidePanel: boolean): boolean {
  return open && !pointerInsidePanel;
}

/** Facts for the status panel. No measured value is invented when no server is connected. */
export function statusFacts({ health, generation, source, mode }: StatusInput): StatusFact[] {
  const mock = apiMode === 'mock' && mode === 'mock';
  const facts: StatusFact[] = [
    { label: 'Mode', value: mock ? 'local demo' : 'server' },
    { label: 'Source', value: sourceLabel(source, mode) },
    { label: 'Generation', value: generation },
  ];
  if (!health) {
    return [
      ...facts,
      { label: 'Data', value: mock ? 'demo fixtures, no server connected' : 'no server facts reported' },
    ];
  }
  return [
    ...facts,
    { label: 'Status', value: health.status },
    { label: 'Service', value: `${health.service} v${health.version}` },
    { label: 'Contract', value: String(health.contract) },
    { label: 'Project', value: health.projectId ?? 'none configured' },
    { label: 'Projects', value: String(health.projectCount) },
    { label: 'Symbols', value: String(health.symbols) },
    { label: 'Cells', value: String(health.cells) },
    { label: 'Layers', value: String(health.layers) },
    { label: 'Domains', value: String(health.domains) },
    { label: 'Tags', value: String(health.tags) },
    { label: 'Tasks', value: String(health.tasks) },
    { label: 'Changed files', value: String(health.changedFileCount) },
  ];
}
