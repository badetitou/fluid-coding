import { describe, expect, it, vi } from 'vitest';
import type { ReviewProgress } from '../../api/reviewProgress';
import { isShortcutBlocked } from './model';
import { createProgressStore, type ProgressApi, type ProgressSnapshot } from './progressStore';

type File = ReviewProgress['files'][number];
const file = (path: string): File => ({ path, status: 'unviewed', kind: null, hash: null, markedAt: null, headAtMark: null });
const state = (revision: number): ReviewProgress => ({
  version: 1,
  key: { project: 'p', repo: '.', base: 'main', branch: 'b' },
  revision,
  recovered: false,
  totals: { files: 2, unviewed: 2, viewed: 0, skimmed: 0, changed: 0 },
  files: [file('a'), file('b')],
  orphans: [],
  rollups: null,
});
const statusOf = (snap: ProgressSnapshot, path: string) => snap.state?.files.find((f) => f.path === path)?.status;

function setup(api: Partial<ProgressApi>) {
  let snap: ProgressSnapshot = { phase: 'loading', error: null, state: null };
  const full: ProgressApi = { load: () => Promise.resolve(state(1)), save: () => Promise.resolve(state(2)), ...api };
  const store = createProgressStore(full, (next) => (snap = next));
  return { store, snap: () => snap };
}

describe('progress store', () => {
  it('refetches after a 409 so the next write carries the fresh revision', async () => {
    const save = vi
      .fn<ProgressApi['save']>()
      .mockRejectedValueOnce(new Error('revision_conflict'))
      .mockImplementation((_ops, rev) => Promise.resolve(state(rev + 1)));
    const load = vi.fn<ProgressApi['load']>().mockResolvedValueOnce(state(1)).mockResolvedValue(state(9));
    const { store, snap } = setup({ save, load });
    await store.load();
    store.apply([{ op: 'mark', path: 'a', kind: 'viewed' }]);
    await store.whenIdle();
    expect(snap().error).toContain('revision_conflict');
    expect(statusOf(snap(), 'a')).toBe('unviewed');
    store.apply([{ op: 'mark', path: 'b', kind: 'viewed' }]);
    await store.whenIdle();
    expect(save).toHaveBeenLastCalledWith([{ op: 'mark', path: 'b', kind: 'viewed' }], 9);
    expect(snap().error).toBeNull();
  });

  it('rolls back only the failed write when two are queued', async () => {
    const save = vi
      .fn<ProgressApi['save']>()
      .mockRejectedValueOnce(new Error('nope'))
      .mockImplementation((_ops, rev) => Promise.resolve({ ...state(rev + 1), files: [file('a'), { ...file('b'), status: 'viewed' as const, kind: 'viewed' as const }] }));
    const { store, snap } = setup({ save });
    await store.load();
    store.apply([{ op: 'mark', path: 'a', kind: 'viewed' }]);
    store.apply([{ op: 'mark', path: 'b', kind: 'viewed' }]);
    expect(statusOf(snap(), 'a')).toBe('viewed');
    expect(statusOf(snap(), 'b')).toBe('viewed');
    await store.whenIdle();
    expect(statusOf(snap(), 'a')).toBe('unviewed');
    expect(statusOf(snap(), 'b')).toBe('viewed');
  });

  it('shows an error when a mark is attempted after a failed load', async () => {
    const { store, snap } = setup({ load: () => Promise.reject(new Error('offline')) });
    await store.load();
    expect(snap().phase).toBe('error');
    store.apply([{ op: 'mark', path: 'a', kind: 'viewed' }]);
    expect(snap().error).toContain('did not load');
    expect(snap().error).toContain('offline');
  });
});

describe('isShortcutBlocked', () => {
  const base = { target: { tagName: 'BODY' }, metaKey: false, ctrlKey: false, altKey: false };
  it('ignores key repeat and open overlays', () => {
    expect(isShortcutBlocked(base)).toBe(false);
    expect(isShortcutBlocked({ ...base, repeat: true })).toBe(true);
    expect(isShortcutBlocked({ ...base, overlayOpen: true })).toBe(true);
  });
});
