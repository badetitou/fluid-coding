// @vitest-environment jsdom
import { cleanup, render, screen } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { RunTimelinePage } from './RunTimelinePage';

const live = vi.hoisted(() => ({ value: {} as Record<string, unknown>, ids: [] as string[] }));
vi.mock('./useLiveTimeline', () => ({
  useLiveTimeline: (key: string) => {
    live.ids.push(key);
    return live.value;
  },
}));
vi.mock('./CatTimeline', () => ({ CatTimeline: () => <div data-testid="cat" /> }));

afterEach(cleanup);

function show(value: Record<string, unknown>, url = '/ai-review/run-timeline?ids=s') {
  live.value = { dataset: null, unavailable: null, error: null, loading: false, live: false, ...value };
  return render(
    <MemoryRouter initialEntries={[url]}>
      <RunTimelinePage />
    </MemoryRouter>,
  );
}

describe('RunTimelinePage', () => {
  it('asks for a session when none is selected', () => {
    show({}, '/ai-review/run-timeline');
    expect(screen.getByText('No session selected')).toBeTruthy();
  });

  it('shows a loading state', () => {
    show({ loading: true });
    expect(screen.getByLabelText('Loading timeline')).toBeTruthy();
  });

  it('says no spans were captured', () => {
    show({ unavailable: 'no_spans' });
    expect(screen.getByText('No spans captured')).toBeTruthy();
  });

  it('says no timing was recorded', () => {
    show({ unavailable: 'no_timing' });
    expect(screen.getByText('No timing recorded for this run')).toBeTruthy();
  });

  it('shows errors, including out of range, in an alert', () => {
    show({ error: 'boom', unavailable: 'out_of_range' });
    expect(screen.getByRole('alert').textContent).toBe('boom');
  });

  it('draws the dataset with a Live pill while live', () => {
    show({ dataset: { v: 2 }, live: true });
    expect(screen.getByTestId('cat')).toBeTruthy();
    expect(screen.getByText('Live')).toBeTruthy();
  });

  it('passes the selection to the hook', () => {
    live.ids.length = 0;
    show({}, '/ai-review/run-timeline?ids=a,b');
    expect(live.ids.at(-1)).toBe('a,b');
  });
});
