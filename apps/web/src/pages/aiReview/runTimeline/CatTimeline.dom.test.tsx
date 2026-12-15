// @vitest-environment jsdom
import { StrictMode } from 'react';
import { cleanup, render, screen, waitFor, act } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { CatDataset } from '@fluid-coding/contracts';
import { CatTimeline } from './CatTimeline';

const viewer = vi.hoisted(() => ({
  created: [] as Array<Record<string, unknown>>,
  replaceData: vi.fn(),
  setTheme: vi.fn(),
  destroy: vi.fn(),
  failCreate: null as Error | null,
}));

vi.mock('@evref-bl/coding-agent-timeline/viewer', () => {
  return {
    createTimeline: (options: Record<string, unknown>) => {
      if (viewer.failCreate) throw viewer.failCreate;
      viewer.created.push(options);
      return { replaceData: viewer.replaceData, setTheme: viewer.setTheme, destroy: viewer.destroy };
    },
  };
});

const data = (calls: number[]) => ({ v: 2, t0: 0, calls }) as unknown as CatDataset;

beforeEach(() => {
  viewer.created.length = 0;
  viewer.replaceData.mockReset();
  viewer.setTheme.mockReset();
  viewer.destroy.mockReset();
  viewer.failCreate = null;
  document.documentElement.dataset.theme = 'fluid-dark';
});
afterEach(cleanup);

describe('CatTimeline', () => {
  it('creates the timeline on three surfaces with the app theme', async () => {
    render(<CatTimeline dataset={data([1])} />);
    await waitFor(() => expect(viewer.created).toHaveLength(1));
    const options = viewer.created[0] as { theme: string; data: unknown; surfaces: Record<string, unknown> };
    expect(options.theme).toBe('dark');
    expect(Object.keys(options.surfaces).sort()).toEqual(['header', 'panel', 'timeline']);
    expect(options.surfaces.header).toBeInstanceOf(HTMLElement);
  });

  it('replaces the data in place when the dataset changes, without a new timeline', async () => {
    const { rerender } = render(<CatTimeline dataset={data([1])} />);
    await waitFor(() => expect(viewer.created).toHaveLength(1));
    const next = data([1, 2]);
    rerender(<CatTimeline dataset={next} />);
    expect(viewer.replaceData).toHaveBeenCalledWith(next);
    expect(viewer.created).toHaveLength(1);
  });

  it('says so in an alert when the viewer refuses the data', async () => {
    const { rerender } = render(<CatTimeline dataset={data([1])} />);
    await waitFor(() => expect(viewer.created).toHaveLength(1));
    viewer.replaceData.mockImplementation(() => {
      throw new Error('bad row');
    });
    rerender(<CatTimeline dataset={data([2])} />);
    expect((await screen.findByRole('alert')).textContent).toContain('bad row');
    expect(viewer.destroy).not.toHaveBeenCalled();
  });

  it('follows the theme and destroys on unmount', async () => {
    const { unmount } = render(<CatTimeline dataset={data([1])} />);
    await waitFor(() => expect(viewer.created).toHaveLength(1));
    await act(async () => {
      document.documentElement.dataset.theme = 'badetitou-light';
    });
    await waitFor(() => expect(viewer.setTheme).toHaveBeenLastCalledWith('light'));
    unmount();
    expect(viewer.destroy).toHaveBeenCalledTimes(1);
  });

  it('survives a StrictMode double mount with exactly one live, driven timeline', async () => {
    const { rerender } = render(
      <StrictMode>
        <CatTimeline dataset={data([1])} />
      </StrictMode>,
    );
    await waitFor(() => expect(viewer.created.length).toBeGreaterThanOrEqual(1));
    await act(async () => {});
    expect(viewer.created).toHaveLength(1);
    expect(viewer.destroy).not.toHaveBeenCalled();
    const next = data([1, 2]);
    rerender(
      <StrictMode>
        <CatTimeline dataset={next} />
      </StrictMode>,
    );
    expect(viewer.replaceData).toHaveBeenCalledWith(next);
    await act(async () => {
      document.documentElement.dataset.theme = 'badetitou-light';
    });
    await waitFor(() => expect(viewer.setTheme).toHaveBeenLastCalledWith('light'));
  });

  it('says so in an alert when the timeline cannot start, then retries with the next dataset', async () => {
    viewer.failCreate = new Error('no canvas');
    const { rerender } = render(<CatTimeline dataset={data([1])} />);
    expect((await screen.findByRole('alert')).textContent).toContain('no canvas');
    expect(viewer.created).toHaveLength(0);
    viewer.failCreate = null;
    const next = data([1, 2]);
    rerender(<CatTimeline dataset={next} />);
    await waitFor(() => expect(viewer.created).toHaveLength(1));
    expect((viewer.created[0] as { data: unknown }).data).toBe(next);
    await waitFor(() => expect(screen.queryByRole('alert')).toBeNull());
  });

  it('clears the alert once a later dataset is accepted', async () => {
    const { rerender } = render(<CatTimeline dataset={data([1])} />);
    await waitFor(() => expect(viewer.created).toHaveLength(1));
    viewer.replaceData.mockImplementationOnce(() => {
      throw new Error('bad row');
    });
    rerender(<CatTimeline dataset={data([2])} />);
    await screen.findByRole('alert');
    rerender(<CatTimeline dataset={data([3])} />);
    await waitFor(() => expect(screen.queryByRole('alert')).toBeNull());
  });

  it('creates the timeline with the newest dataset when it changed before the chunk loaded', async () => {
    const { rerender } = render(<CatTimeline dataset={data([1])} />);
    const newer = data([1, 2]);
    rerender(<CatTimeline dataset={newer} />);
    await waitFor(() => expect(viewer.created).toHaveLength(1));
    expect((viewer.created[0] as { data: unknown }).data).toBe(newer);
  });

  it('keeps the dark mode for high-contrast when the OS prefers dark, light when it prefers light', async () => {
    let light = false;
    const listeners = new Set<() => void>();
    vi.stubGlobal('matchMedia', () => ({
      get matches() {
        return light;
      },
      addEventListener: (_: string, fn: () => void) => listeners.add(fn),
      removeEventListener: (_: string, fn: () => void) => listeners.delete(fn),
    }));
    document.documentElement.dataset.theme = 'high-contrast';
    render(<CatTimeline dataset={data([1])} />);
    await waitFor(() => expect(viewer.created).toHaveLength(1));
    expect((viewer.created[0] as { theme: string }).theme).toBe('dark');
    light = true;
    await act(async () => listeners.forEach((fn) => fn()));
    await waitFor(() => expect(viewer.setTheme).toHaveBeenLastCalledWith('light'));
    vi.unstubAllGlobals();
  });
});
