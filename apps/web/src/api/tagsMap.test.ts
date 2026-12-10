import { beforeEach, describe, expect, it, vi } from 'vitest';

const transport = vi.hoisted(() => ({ sendJson: vi.fn() }));
vi.mock('./client', () => ({ apiMode: 'server', sendJson: transport.sendJson }));

import type { TagsMapRequest } from '@fluid-coding/contracts';
import { tagsMapApi } from './tagsMap';

const request: TagsMapRequest = { roots: [], expanded: ['crate:a'], mode: 'containment' };

describe('tags map API seam', () => {
  beforeEach(() => transport.sendJson.mockReset());

  it('posts the question and returns the typed state', async () => {
    transport.sendJson.mockResolvedValue({ state: 'indexing', generation: 'model:1', modelLanguages: [] });
    await expect(tagsMapApi.map(request)).resolves.toMatchObject({ state: 'indexing' });
    expect(transport.sendJson).toHaveBeenCalledWith('/analysis/tags/map', 'POST', request);
  });

  it('refuses an answer that breaks the contract', async () => {
    transport.sendJson.mockResolvedValue({ state: 'maybe' });
    await expect(tagsMapApi.map(request)).rejects.toThrow();
  });
});
