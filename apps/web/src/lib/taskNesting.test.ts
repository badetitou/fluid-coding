import type { Task } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import {
  childRowLabel,
  childWindow,
  expansionForKey,
  nextRow,
  openChildrenNotice,
  parentChipLabel,
  parentIsOnBoard,
  progressAriaText,
  progressLabel,
  progressSegments,
  readExpanded,
  subtasksState,
  toggleLabel,
  trailAfterBack,
  trailAfterOpen,
  writeExpanded,
} from './taskNesting';

const child = (number: number) => ({ key: `local:${number}`, number, title: `Child ${number}`, status: 'todo' as const });

describe('progress', () => {
  it('labels a parent and says nothing for a task without children', () => {
    expect(progressLabel({ total: 5, done: 2, inProgress: 1 })).toBe('2/5 done');
    expect(progressLabel({ total: 0, done: 0, inProgress: 0 })).toBeNull();
    expect(progressLabel(undefined)).toBeNull();
    expect(progressAriaText({ total: 5, done: 2, inProgress: 1 })).toBe('2 of 5 sub-tasks done');
  });

  it('splits the bar into done, in progress and open', () => {
    const segments = progressSegments({ total: 4, done: 1, inProgress: 1 });
    expect(segments).toEqual({ done: 25, inProgress: 25, open: 50 });
    expect(progressSegments({ total: 0, done: 0, inProgress: 0 })).toEqual({ done: 0, inProgress: 0, open: 0 });
  });

  it('names the toggle with the count and the state', () => {
    expect(toggleLabel(5, false)).toBe('Show 5 sub-tasks');
    expect(toggleLabel(1, true)).toBe('Hide 1 sub-task');
  });
});

describe('parent chip', () => {
  const sub = (overrides: Partial<Task>) => ({ parent: 'github:o/r#12', parentTitle: 'Export orders', ...overrides });

  it('shows the parent number and title, or the key alone off-board', () => {
    expect(parentChipLabel(sub({}))).toBe('↳ #12 Export orders');
    expect(parentChipLabel(sub({ parentTitle: undefined }))).toBe('↳ #12');
    expect(parentChipLabel({})).toBeNull();
    expect(parentChipLabel({ parent: 'local:3', parentTitle: 'Parent' })).toBe('↳ local:3 Parent');
  });

  it('is a button only when the parent is on the board', () => {
    expect(parentIsOnBoard(sub({}))).toBe(true);
    expect(parentIsOnBoard(sub({ parentStatus: 'archived' }))).toBe(false);
    expect(parentIsOnBoard(sub({ parentTitle: undefined }))).toBe(false);
  });
});

describe('child list', () => {
  const items = Array.from({ length: 14 }, (_, index) => child(index + 1));

  it('folds rows beyond the limit and keeps the total honest', () => {
    const folded = childWindow(items, 14, 6, false);
    expect(folded.rows).toHaveLength(6);
    expect(folded.hidden).toBe(8);
    expect(childWindow(items, 14, 6, true).hidden).toBe(0);
    expect(childWindow(items.slice(0, 3), 60, 6, false).unlisted).toBe(57);
  });

  it('describes a row for assistive tech, with the status name', () => {
    expect(childRowLabel(child(7))).toBe('#7 Child 7, Todo');
  });

  it('moves between rows without wrapping', () => {
    expect(nextRow(0, 'ArrowDown', 3)).toBe(1);
    expect(nextRow(2, 'ArrowDown', 3)).toBe(2);
    expect(nextRow(0, 'ArrowUp', 3)).toBe(0);
    expect(nextRow(0, 'ArrowDown', 0)).toBe(-1);
  });
});

describe('keyboard and notices', () => {
  it('expands on Right and collapses on Left only when it changes something', () => {
    expect(expansionForKey('ArrowRight', false)).toBe(true);
    expect(expansionForKey('ArrowRight', true)).toBeNull();
    expect(expansionForKey('ArrowLeft', true)).toBe(false);
    expect(expansionForKey('Enter', false)).toBeNull();
  });

  it('words the open sub-tasks notice and stays silent for none', () => {
    expect(openChildrenNotice(3)).toBe('3 sub-tasks still open');
    expect(openChildrenNotice(1)).toBe('1 sub-task still open');
    expect(openChildrenNotice(undefined)).toBeNull();
  });
});

describe('panel section state', () => {
  const idle = { loading: false, error: null };
  const counts = { total: 2, done: 0, inProgress: 0 };

  it('shows a parent, hides a flat task, and waits or fails for a sub-task without its parent', () => {
    expect(subtasksState({ childCounts: counts }, false, { loading: true, error: null })).toBe('ready');
    expect(subtasksState({}, false, idle)).toBe('hidden');
    expect(subtasksState({ parent: 'local:1' }, true, idle)).toBe('ready');
    expect(subtasksState({ parent: 'local:1' }, false, { loading: true, error: null })).toBe('loading');
    expect(subtasksState({ parent: 'local:1' }, false, { loading: false, error: 'down' })).toBe('error');
    expect(subtasksState({ parent: 'local:1' }, false, idle)).toBe('hidden');
  });
});

describe('expanded state and trail', () => {
  const memory = () => {
    const data = new Map<string, string>();
    return {
      getItem: (key: string) => data.get(key) ?? null,
      setItem: (key: string, value: string) => void data.set(key, value),
    };
  };

  it('keeps the expanded parents per session and survives bad data', () => {
    const storage = memory();
    writeExpanded(storage, new Set(['local:1', 'local:2']));
    expect([...readExpanded(storage)]).toEqual(['local:1', 'local:2']);
    storage.setItem('fluid-coding.board.expanded', '{oops');
    expect(readExpanded(storage).size).toBe(0);
    expect(readExpanded(null).size).toBe(0);
    expect(() => writeExpanded({ setItem: () => { throw new Error('full'); } }, new Set())).not.toThrow();
  });

  it('records where Back returns to', () => {
    const trail = trailAfterOpen(trailAfterOpen([], 'local:1'), 'local:2');
    expect(trail).toEqual(['local:1', 'local:2']);
    expect(trailAfterBack(trail)).toEqual({ trail: ['local:1'], key: 'local:2' });
    expect(trailAfterBack([])).toEqual({ trail: [], key: null });
    expect(trailAfterOpen([], null)).toEqual([]);
  });
});
