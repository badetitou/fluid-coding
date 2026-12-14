import { beforeEach, describe, expect, it } from 'vitest';
import type { Now } from '@fluid-coding/contracts';
import { mockNow } from '../../mock/now';
import { BOARD_FALLBACK, firstAction, firstActionPending, markFirstActionDone, resetFirstAction } from './firstAction';

function withNeeds(items: Now['needsYou']['items'], patches: Now['toReview']['patches']['items'] = []): Now {
  return {
    ...mockNow,
    needsYou: { count: items.length, items },
    toReview: { patches: { count: patches.length, items: patches } },
  };
}

describe('firstAction', () => {
  it('falls back to the Board without data', () => {
    expect(firstAction(null)).toEqual(BOARD_FALLBACK);
  });

  it('opens the intake when nothing waits', () => {
    expect(firstAction(withNeeds([]))).toEqual({ path: '/board', dock: { kind: 'intake' } });
  });

  it('opens a question on its conversation', () => {
    const now = withNeeds([
      { kind: 'question', sessionId: 's1', taskKey: 'local:1', title: 't', question: 'q?', unblocks: 1, since: null },
    ]);
    expect(firstAction(now)).toEqual({ path: '/board', dock: { kind: 'conversation', conversationId: 's1' } });
  });

  it('opens a patch on its branch, encoded', () => {
    const now = withNeeds(
      [{ kind: 'patch', patchId: 'p1', taskKey: 'local:1', summary: 's', fileCount: 1, unblocks: 0, since: null }],
      [{ id: 'p1', taskKey: 'local:1', branch: 'feat/a b', summary: 's', fileCount: 1 }],
    );
    expect(firstAction(now).path).toBe('/review/changes?branch=feat%2Fa%20b');
  });

  it('opens a patch without a known branch on plain changes', () => {
    const now = withNeeds([
      { kind: 'patch', patchId: 'gone', taskKey: 'local:1', summary: 's', fileCount: 1, unblocks: 0, since: null },
    ]);
    expect(firstAction(now)).toEqual({ path: '/review/changes', dock: null });
  });

  it('opens a task in review on the Board', () => {
    const now = withNeeds([{ kind: 'taskInReview', taskKey: 'local:2', title: 't', unblocks: 0, since: null }]);
    expect(firstAction(now)).toEqual({ path: '/board', dock: null });
  });

  it('uses only the first item', () => {
    expect(firstAction(mockNow).path).toContain('/review/changes');
  });
});

describe('first action turn', () => {
  beforeEach(resetFirstAction);
  it('is pending until marked done', () => {
    expect(firstActionPending()).toBe(true);
    expect(firstActionPending()).toBe(true);
    markFirstActionDone();
    expect(firstActionPending()).toBe(false);
  });
});
