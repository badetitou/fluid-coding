import { beforeEach, describe, expect, it, vi } from 'vitest';

const transport = vi.hoisted(() => ({ getJson: vi.fn(), sendJson: vi.fn() }));
vi.mock('../api/client', () => ({
  apiMode: 'server',
  apiBase: '/api',
  getJson: transport.getJson,
  sendJson: transport.sendJson,
}));

import { settingsApi } from '../api/settings';
import { generalSettingsViewSchema } from '@fluid-coding/contracts';

const general = {
  version: 1,
  providers: [
    {
      id: 'opencode',
      label: 'opencode',
      command: 'opencode',
      detected: false,
      path: null,
      source: 'default',
    },
    { id: 'codex', label: 'Codex', command: 'codex', detected: false, path: null, source: 'default' },
    {
      id: 'claude',
      label: 'Claude',
      command: 'claude -p',
      detected: true,
      path: '/usr/local/bin/claude',
      source: 'default',
    },
    { id: 'copilot', label: 'Copilot', command: 'copilot', detected: false, path: null, source: 'default' },
  ],
  selected: 'claude',
  effectiveCommand: 'claude -p',
};

const project = {
  configured: true,
  id: 'atlas',
  name: 'Atlas',
  root: '/work/atlas',
  repos: [],
  defaultTrust: 'task',
  plugins: [],
  tags: ['core'],
  taskProviders: ['local'],
  dataSource: 'real',
  warnings: [],
};

describe('settings API seam in server mode', () => {
  beforeEach(() => {
    transport.getJson.mockReset();
    transport.sendJson.mockReset();
  });

  it('reads and validates general and project views', async () => {
    transport.getJson.mockResolvedValueOnce(general).mockResolvedValueOnce(project);
    expect((await settingsApi.general()).selected).toBe('claude');
    expect((await settingsApi.project()).dataSource).toBe('real');
    expect(transport.getJson.mock.calls.map((call) => call[0])).toEqual([
      '/settings/general',
      '/settings/project',
    ]);
  });

  it('sends an explicit patch on save and parses the response', async () => {
    transport.sendJson.mockResolvedValueOnce({ ...general, defaultAgent: 'codex', effectiveCommand: 'codex' });
    const next = await settingsApi.patchGeneral({ defaultAgent: 'codex', commands: { claude: 'claude -p' } });
    expect(generalSettingsViewSchema.parse(next).defaultAgent).toBe('codex');
    expect(transport.sendJson).toHaveBeenCalledWith(
      '/settings/general',
      'PATCH',
      { defaultAgent: 'codex', commands: { claude: 'claude -p' } },
    );
  });

  it('rejects invalid server payloads before they reach the UI', async () => {
    transport.getJson.mockResolvedValueOnce({ ...general, version: 2 });
    await expect(settingsApi.general()).rejects.toThrow();
    expect(() => settingsApi.patchGeneral({ defaultAgent: 7 as never })).toThrow();
  });
});
