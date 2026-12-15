// @vitest-environment jsdom
import { act, cleanup, renderHook } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { CatDataset } from '@fluid-coding/contracts';
import { TimelineUnavailableError } from '../../../api/timeline';
import { MAX_IDLE_POLLS } from '../../../lib/livePolling';
import { useLiveTimeline } from './useLiveTimeline';

const api = vi.hoisted(() => ({ fetch: vi.fn() }));
vi.mock('../../../api/timeline', async (original) => ({
  ...(await original<typeof import('../../../api/timeline')>()),
  fetchTimelineDataset: api.fetch,
}));

const ds = (calls: number[], built = 'a') => ({ v: 2, t0: 0, calls, built }) as unknown as CatDataset;

beforeEach(() => {
  vi.useFakeTimers();
  api.fetch.mockReset();
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe('useLiveTimeline', () => {
  it('loads, keeps the same object when only built changes, and re-fetches each second', async () => {
    const first = ds([1]);
    api.fetch.mockResolvedValueOnce(first).mockResolvedValue(ds([1], 'b'));
    const { result } = renderHook(() => useLiveTimeline('s'));
    expect(result.current.loading).toBe(true);
    await act(async () => {});
    expect(result.current.dataset).toBe(first);
    expect(result.current.live).toBe(true);
    await act(async () => void (await vi.advanceTimersByTimeAsync(1000)));
    expect(api.fetch).toHaveBeenCalledTimes(2);
    expect(result.current.dataset).toBe(first);
  });

  it('takes a changed dataset', async () => {
    const next = ds([1, 2]);
    api.fetch.mockResolvedValueOnce(ds([1])).mockResolvedValue(next);
    const { result } = renderHook(() => useLiveTimeline('s'));
    await act(async () => {});
    await act(async () => void (await vi.advanceTimersByTimeAsync(1000)));
    expect(result.current.dataset).toBe(next);
  });

  it('reports a refusal code and an error, retrying after 3 s on an error', async () => {
    api.fetch.mockRejectedValueOnce(new TimelineUnavailableError('none', 'no_spans'));
    const { result } = renderHook(() => useLiveTimeline('s'));
    await act(async () => {});
    expect(result.current.unavailable).toBe('no_spans');
    expect(result.current.loading).toBe(false);
    api.fetch.mockReset();
    api.fetch.mockRejectedValueOnce(new Error('down')).mockResolvedValue(ds([1]));
    await act(async () => void (await vi.advanceTimersByTimeAsync(1000)));
    expect(result.current.error).toBe('down');
    await act(async () => void (await vi.advanceTimersByTimeAsync(2999)));
    expect(api.fetch).toHaveBeenCalledTimes(1);
    await act(async () => void (await vi.advanceTimersByTimeAsync(1)));
    expect(result.current.error).toBeNull();
    expect(result.current.dataset).not.toBeNull();
  });

  it('slows to 3 s after MAX_IDLE_POLLS unchanged polls', async () => {
    api.fetch.mockResolvedValue(ds([1]));
    renderHook(() => useLiveTimeline('s'));
    await act(async () => {});
    for (let i = 0; i < MAX_IDLE_POLLS; i += 1) await act(async () => void (await vi.advanceTimersByTimeAsync(1000)));
    const calls = api.fetch.mock.calls.length;
    await act(async () => void (await vi.advanceTimersByTimeAsync(2999)));
    expect(api.fetch).toHaveBeenCalledTimes(calls);
    await act(async () => void (await vi.advanceTimersByTimeAsync(1)));
    expect(api.fetch).toHaveBeenCalledTimes(calls + 1);
  });

  it('keeps the last dataset after an error and retries after 3 s', async () => {
    const first = ds([1]);
    api.fetch.mockResolvedValueOnce(first).mockRejectedValueOnce(new Error('down')).mockResolvedValue(first);
    const { result } = renderHook(() => useLiveTimeline('s'));
    await act(async () => {});
    await act(async () => void (await vi.advanceTimersByTimeAsync(1000)));
    expect(result.current.error).toBe('down');
    expect(result.current.dataset).toBe(first);
    await act(async () => void (await vi.advanceTimersByTimeAsync(2999)));
    expect(api.fetch).toHaveBeenCalledTimes(2);
    await act(async () => void (await vi.advanceTimersByTimeAsync(1)));
    expect(api.fetch).toHaveBeenCalledTimes(3);
    expect(result.current.error).toBeNull();
  });

  it('lets a refusal replace the data, and a later dataset recover from it', async () => {
    const next = ds([1, 2]);
    api.fetch
      .mockResolvedValueOnce(ds([1]))
      .mockRejectedValueOnce(new TimelineUnavailableError('no timing', 'no_timing'))
      .mockRejectedValueOnce(new TimelineUnavailableError('too far', 'out_of_range'))
      .mockResolvedValue(next);
    const { result } = renderHook(() => useLiveTimeline('s'));
    await act(async () => {});
    await act(async () => void (await vi.advanceTimersByTimeAsync(1000)));
    expect(result.current).toMatchObject({ dataset: null, unavailable: 'no_timing', error: null });
    await act(async () => void (await vi.advanceTimersByTimeAsync(1000)));
    expect(result.current).toMatchObject({ unavailable: 'out_of_range', error: 'too far' });
    await act(async () => void (await vi.advanceTimersByTimeAsync(1000)));
    expect(result.current).toMatchObject({ dataset: next, unavailable: null, error: null });
  });

  it('drops the old data when the selection changes and never overlaps requests', async () => {
    api.fetch.mockResolvedValueOnce(ds([1])).mockImplementation(() => new Promise(() => {}));
    const { result, rerender } = renderHook(({ k }) => useLiveTimeline(k), { initialProps: { k: 'a' } });
    await act(async () => {});
    expect(result.current.dataset).not.toBeNull();
    rerender({ k: 'b' });
    expect(result.current.dataset).toBeNull();
    expect(result.current.loading).toBe(true);
    await act(async () => void (await vi.advanceTimersByTimeAsync(10_000)));
    expect(api.fetch).toHaveBeenCalledTimes(2);
  });

  it('does nothing without a selection', () => {
    const { result } = renderHook(() => useLiveTimeline(''));
    expect(api.fetch).not.toHaveBeenCalled();
    expect(result.current).toMatchObject({ dataset: null, loading: false, live: false });
  });
});
