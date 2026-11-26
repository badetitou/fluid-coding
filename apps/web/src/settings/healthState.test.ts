import { describe, expect, it } from 'vitest';
import { initialSettingsHealth, settingsHealthFromResponse, settingsHealthPill } from './healthState';

const response = {
  status: 'ok',
  service: 'fluid-server',
  version: '0.1.0-alpha.3',
  contract: 1,
  dataSource: 'real',
  generation: 'real:atlas',
  projectId: 'atlas',
  projectCount: 3,
  warnings: [],
  symbols: 128,
  cells: 12,
  layers: 4,
  domains: 3,
  tags: 17,
  tasks: 5,
  changedFiles: [],
};

describe('settings health model', () => {
  it('starts as demo fixtures in mock mode and as a pending check in server mode', () => {
    const mock = settingsHealthPill(initialSettingsHealth('mock'), 'mock');
    expect(mock).toMatchObject({ label: 'demo fixtures', tone: 'warn' });
    expect(mock.title).toContain('no server is connected');

    const loading = settingsHealthPill(initialSettingsHealth('server'), 'server');
    expect(loading.label).toContain('/api/health');
    expect(loading.label).not.toContain('connected');
  });

  it('labels a server response with the dataSource the server reported', () => {
    const real = settingsHealthPill(settingsHealthFromResponse(response), 'server');
    expect(real).toMatchObject({ label: 'fluid-server · ok · real project', tone: 'good' });

    const demo = settingsHealthPill(
      settingsHealthFromResponse({ ...response, dataSource: 'demo', projectId: null }),
      'server',
    );
    expect(demo).toMatchObject({ label: 'fluid-server · ok · demo project', tone: 'warn' });
    expect(demo.title).toContain('none configured');
  });

  it('does not claim connectivity when health is missing or malformed', () => {
    const state = settingsHealthFromResponse({ status: 'ok' });
    expect(state).toEqual({ kind: 'error', message: '/health response is not recognized' });
    const pill = settingsHealthPill(state, 'server');
    expect(pill.label).toBe('health unavailable');
    expect(pill.title).toContain('/health response is not recognized');

    const failed = { kind: 'error', message: '/health failed: 503 Service Unavailable' } as const;
    expect(settingsHealthPill(failed, 'server').title).toContain('503 Service Unavailable');
  });
});
