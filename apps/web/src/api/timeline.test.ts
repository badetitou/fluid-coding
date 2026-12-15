import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const transport = vi.hoisted(() => ({ getJson: vi.fn() }));
vi.mock('./client', async (importOriginal) => ({
  ...(await importOriginal<typeof import('./client')>()),
  getJson: transport.getJson,
}));

import { ApiRequestError } from './client';
import { fetchTimelineDataset, TimelineUnavailableError, TooManyTimelineIdsError } from './timeline';

const path = resolve(dirname(fileURLToPath(import.meta.url)), '../../../../fixtures/contracts/cat-timeline.json');
const expected = (JSON.parse(readFileSync(path, 'utf8')) as { expected: unknown }).expected;

describe('fetchTimelineDataset', () => {
  beforeEach(() => {
    transport.getJson.mockReset();
  });

  it('asks for the ids and parses the dataset', async () => {
    transport.getJson.mockResolvedValue(expected);
    await expect(fetchTimelineDataset(['a', 'b'])).resolves.toMatchObject({ v: 2 });
    expect(transport.getJson).toHaveBeenCalledWith('/session-analysis/timeline?ids=a%2Cb');
  });

  it('refuses more than 20 ids instead of dropping the rest', async () => {
    const ids = Array.from({ length: 21 }, (_, n) => `s${n}`);
    await expect(fetchTimelineDataset(ids)).rejects.toBeInstanceOf(TooManyTimelineIdsError);
    expect(transport.getJson).not.toHaveBeenCalled();
    transport.getJson.mockResolvedValue(expected);
    await fetchTimelineDataset(ids.slice(0, 20));
    expect(String(transport.getJson.mock.calls[0]?.[0]).split('%2C')).toHaveLength(20);
  });

  it('counts distinct trimmed ids, as the server does', async () => {
    const ids = Array.from({ length: 20 }, (_, n) => `s${n}`);
    transport.getJson.mockResolvedValue(expected);
    await fetchTimelineDataset([...ids, ' s0 ', 's1', '']);
    expect(String(transport.getJson.mock.calls[0]?.[0]).split('%2C')).toHaveLength(20);
  });

  it.each(['no_spans', 'no_timing', 'out_of_range'] as const)('types the %s refusal', async (code) => {
    transport.getJson.mockImplementation(() => Promise.reject(new ApiRequestError('refused', code)));
    const error = await fetchTimelineDataset(['a']).catch((e: unknown) => e);
    expect(error).toBeInstanceOf(TimelineUnavailableError);
    expect(error).toMatchObject({ code });
  });

  it('leaves other failures and bad payloads as they are', async () => {
    transport.getJson.mockImplementation(() => Promise.reject(new ApiRequestError('boom', null)));
    await expect(fetchTimelineDataset(['a'])).rejects.toBeInstanceOf(ApiRequestError);
    transport.getJson.mockResolvedValue({ v: 1 });
    await expect(fetchTimelineDataset(['a'])).rejects.toThrow();
  });
});
