import type { ReviewOption, ReviewState } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import {
  menuTrigger,
  echoValue,
  parseReviewIntent,
  resolveIntent,
  reviewHref,
  scopeBar,
  scopeKey,
  taskNumber,
  visibleMissing,
  withoutReviewIntent,
} from './reviewScope';

const option = (branch: string, kind: ReviewOption['kind'], extra: Partial<ReviewOption> = {}): ReviewOption => ({
  branch, kind, path: null, taskKey: null, ahead: null, current: false, deleteBlocker: null, ...extra,
});
const options = [
  option('main', 'main', { path: '/repo' }),
  option('14-fix', 'task', { path: '/repo/.wt/14', taskKey: 'local:14' }),
  option('spike', 'branch'),
];
const active = (taskKey: string | null): ReviewState => ({
  active: { branch: '14-fix', path: '/repo/.wt/14', base: 'main', taskKey },
  options,
});

describe('review intent', () => {
  it('reads task, branch and worktree links; the first present wins', () => {
    expect(parseReviewIntent('?task=local%3A14')).toEqual({ kind: 'task', value: 'local:14' });
    expect(parseReviewIntent('?worktree=/a&branch=b')).toEqual({ kind: 'branch', value: 'b' });
    expect(parseReviewIntent('?worktree=%2Fa')).toEqual({ kind: 'worktree', value: '/a' });
  });
  it('ignores empty values, patch links and no query', () => {
    expect(parseReviewIntent('')).toBeNull();
    expect(parseReviewIntent('?task=')).toBeNull();
    expect(parseReviewIntent('?patch=p1')).toBeNull();
  });
  it('builds a link that parses back', () => {
    const href = reviewHref({ kind: 'task', value: 'github:o/r#3' });
    expect(parseReviewIntent(href.slice(href.indexOf('?')))).toEqual({ kind: 'task', value: 'github:o/r#3' });
  });
  it('strips the scope request and keeps other parameters', () => {
    expect(withoutReviewIntent('?task=local%3A14&ids=1')).toBe('?ids=1');
    expect(withoutReviewIntent('?task=x')).toBe('');
  });
});

describe('resolveIntent', () => {
  it('finds the task worktree, branch or path', () => {
    expect(resolveIntent({ kind: 'task', value: 'local:14' }, options)?.branch).toBe('14-fix');
    expect(resolveIntent({ kind: 'branch', value: 'spike' }, options)?.branch).toBe('spike');
    expect(resolveIntent({ kind: 'worktree', value: '/repo/.wt/14' }, options)?.branch).toBe('14-fix');
  });
  it('does not resolve the main checkout or unknown names', () => {
    expect(resolveIntent({ kind: 'worktree', value: '/repo' }, options)).toBeNull();
    expect(resolveIntent({ kind: 'task', value: 'local:99' }, options)).toBeNull();
  });
});

describe('scope labels', () => {
  it('numbers local and forge tasks', () => {
    expect(taskNumber('local:14')).toBe('#14');
    expect(taskNumber('github:o/r#7')).toBe('#7');
    expect(taskNumber('odd')).toBe('odd');
  });
  it('names the task, a bare branch or the main checkout', () => {
    expect(scopeBar(active('local:14'), 'Fix login').label).toBe('Reviewing #14 Fix login');
    expect(scopeBar(active('local:14'), null).label).toBe('Reviewing #14');
    expect(scopeBar(active(null), null).label).toBe('Reviewing branch 14-fix');
    expect(scopeBar({ active: null, options }, null)).toEqual({
      reviewing: false, label: 'Reviewing the main checkout', detail: null,
    });
  });
  it('shows the scope in the topbar only while reviewing', () => {
    expect(menuTrigger({ active: null, options })).toEqual({ label: 'Review a branch', reviewing: false });
    expect(menuTrigger(active('local:14'))).toEqual({ label: 'Reviewing 14-fix', reviewing: true });
  });
});

describe('missing request message', () => {
  it('is tied to the scope it was raised under', () => {
    expect(scopeKey({ active: null, options })).toBeNull();
    expect(scopeKey(active('local:14'))).toBe('14-fix');
  });
  it('shows only under the same scope and clears when the scope changes', () => {
    const missing = { intent: { kind: 'task' as const, value: 'local:9' }, scope: null };
    expect(visibleMissing(missing, { active: null, options })?.value).toBe('local:9');
    expect(visibleMissing(missing, active('local:14'))).toBeNull();
    expect(visibleMissing(null, { active: null, options })).toBeNull();
    expect(visibleMissing(missing, null)).toBeNull();
  });
  it('cuts long echoed values', () => {
    expect(echoValue('short')).toBe('short');
    expect(echoValue('x'.repeat(100))).toBe(`${'x'.repeat(60)}…`);
  });
});
