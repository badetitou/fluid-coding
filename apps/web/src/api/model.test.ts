import { beforeEach, describe, expect, it, vi } from 'vitest';

const transport = vi.hoisted(() => ({ getJson: vi.fn() }));
vi.mock('./client', () => ({ apiMode: 'server', getJson: transport.getJson }));

import { modelApi } from './model';

describe('model API seam', () => {
  beforeEach(() => transport.getJson.mockReset());

  it('validates the status', async () => {
    transport.getJson.mockResolvedValue({
      state: 'indexing',
      generation: 'model:1',
      languages: [],
      entities: 0,
      relations: 0,
      buildMs: 0,
    });
    await expect(modelApi.status()).resolves.toMatchObject({ state: 'indexing' });
    expect(transport.getJson).toHaveBeenCalledWith('/model/status');
  });

  it('rejects a malformed analysis', async () => {
    transport.getJson.mockResolvedValue({ generation: 'model:1' });
    await expect(modelApi.analysis()).rejects.toThrow();
    expect(transport.getJson).toHaveBeenCalledWith('/model/analysis');
  });
});
