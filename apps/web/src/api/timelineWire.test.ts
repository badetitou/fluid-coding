import { afterEach, describe, expect, it, vi } from 'vitest';
import { fetchTimelineDataset, TimelineUnavailableError } from './timeline';

describe('fetchTimelineDataset over the wire', () => {
  afterEach(() => vi.unstubAllGlobals());

  it.each(['no_spans', 'no_timing', 'out_of_range'] as const)('types a real 422 %s body', async (code) => {
    const body = JSON.stringify({ code, error: 'nothing to draw', files: [] });
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(new Response(body, { status: 422, statusText: 'Unprocessable' })));
    const error = await fetchTimelineDataset(['a']).catch((e: unknown) => e);
    expect(error).toBeInstanceOf(TimelineUnavailableError);
    expect(error).toMatchObject({ code });
  });
});
