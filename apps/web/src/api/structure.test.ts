import { beforeEach, describe, expect, it, vi } from 'vitest';

const transport = vi.hoisted(() => ({ getJson: vi.fn() }));
vi.mock('./client', () => ({ apiMode: 'server', getJson: transport.getJson }));

import { structureApi } from './structure';

const header = {
  generation: 'model:1',
  modelLanguages: [],
};

describe('structure API seam', () => {
  beforeEach(() => transport.getJson.mockReset());

  it('returns the typed indexing state of the matrix', async () => {
    transport.getJson.mockResolvedValue({ ...header, state: 'indexing' });
    await expect(structureApi.matrix()).resolves.toMatchObject({ state: 'indexing' });
    expect(transport.getJson).toHaveBeenCalledWith('/structure/matrix');
  });

  it('returns an empty impact for the graph and impact routes', async () => {
    transport.getJson.mockResolvedValue({
      ...header,
      state: 'ready',
      impact: {
        base: 'HEAD',
        changedFiles: 0,
        deletedFiles: [],
        changedEntities: [],
        changedCells: [],
        impactedCells: [],
        reached: [],
        reachedTotal: 0,
        unplacedKeys: [],
      },
    });
    await expect(structureApi.impact()).resolves.toMatchObject({ state: 'ready' });
    expect(transport.getJson).toHaveBeenCalledWith('/structure/impact');
    transport.getJson.mockResolvedValue({ ...header, state: 'unsupported' });
    await expect(structureApi.graph()).resolves.toMatchObject({ state: 'unsupported' });
    expect(transport.getJson).toHaveBeenLastCalledWith('/structure/graph');
  });

  it('rejects a malformed answer', async () => {
    transport.getJson.mockResolvedValue({ state: 'ready' });
    await expect(structureApi.matrix()).rejects.toThrow();
  });
});
