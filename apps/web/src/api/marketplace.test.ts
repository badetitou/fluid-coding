import { beforeEach, describe, expect, it, vi } from 'vitest';

const transport = vi.hoisted(() => ({ getJson: vi.fn(), sendJson: vi.fn() }));
vi.mock('./client', () => ({
  apiMode: 'server',
  getJson: transport.getJson,
  sendJson: transport.sendJson,
}));

import { pluginSettings, savePluginSettings } from './marketplace';

describe('plugin settings API seam', () => {
  beforeEach(() => {
    transport.getJson.mockReset();
    transport.sendJson.mockReset();
  });

  it('reads the persisted Structure choice', async () => {
    transport.getJson.mockResolvedValue({ structure: { showAllNodes: true } });
    await expect(pluginSettings()).resolves.toEqual({ structure: { showAllNodes: true } });
    expect(transport.getJson).toHaveBeenCalledWith('/plugins/settings');
  });

  it('persists the choice with one PUT of the per-plugin settings', async () => {
    const body = { structure: { showAllNodes: true } };
    transport.sendJson.mockResolvedValue(body);
    await expect(savePluginSettings(body)).resolves.toEqual(body);
    expect(transport.sendJson).toHaveBeenCalledWith('/plugins/settings', 'PUT', body);
  });
});
