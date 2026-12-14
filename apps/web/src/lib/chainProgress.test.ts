import { describe, expect, it } from 'vitest';
import type { TaskChild } from '@fluid-coding/contracts';
import { chainProgress } from './chainProgress';

const child = (n: number, status: TaskChild['status'], title = `Step ${n}`): TaskChild => ({ key: `local:${n}`, number: n, title, status });
const counts = (total: number, done: number, inProgress: number) => ({ total, done, inProgress });

describe('chainProgress', () => {
  it('shows nothing without children', () => {
    expect(chainProgress({})).toBeNull();
    expect(chainProgress({ childCounts: counts(0, 0, 0) })).toBeNull();
  });
  it('reports a finished chain', () => {
    const chain = chainProgress({ childCounts: counts(2, 2, 0), childItems: [child(1, 'done'), child(2, 'done')] });
    expect(chain?.state).toBe('done');
    expect(chain?.label).toBe('2 of 2 done');
  });
  it('counts children in review and says it waits', () => {
    const chain = chainProgress({
      childCounts: counts(5, 2, 0),
      childItems: [child(1, 'done'), child(2, 'done'), child(3, 'in_review'), child(4, 'todo'), child(5, 'todo')],
    });
    expect(chain?.state).toBe('waiting');
    expect(chain?.label).toBe('2 of 5 done · 1 in review · waiting on review');
  });
  it('names the child in progress', () => {
    const chain = chainProgress({ childCounts: counts(3, 1, 1), childItems: [child(1, 'done'), child(2, 'in_progress', 'Export'), child(3, 'todo')] });
    expect(chain?.state).toBe('running');
    expect(chain?.current?.key).toBe('local:2');
    expect(chain?.ariaLabel).toContain('current sub-task #2 Export');
  });
  it('is idle when nothing runs or waits', () => {
    const chain = chainProgress({ childCounts: counts(2, 0, 0), childItems: [child(1, 'todo'), child(2, 'todo')] });
    expect(chain?.state).toBe('idle');
    expect(chain?.label).toBe('0 of 2 done · idle');
  });
  it('works from counts alone when the list is capped', () => {
    const chain = chainProgress({ childCounts: counts(40, 3, 1), childItems: [child(1, 'done')] });
    expect(chain?.state).toBe('running');
    expect(chain?.current).toBeUndefined();
  });
});
