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

  it('opens a patch on its task in Review, encoded', () => {
    const now = withNeeds([
      { kind: 'patch', patchId: 'p1', taskKey: 'owner/repo#1', summary: 's', fileCount: 1, unblocks: 0, since: null },
    ]);
    expect(firstAction(now)).toEqual({ path: '/review/changes?task=owner%2Frepo%231', dock: null });
  });

  it('prefers the branch of the patch when toReview knows it, encoded', () => {
    const now = withNeeds(
      [{ kind: 'patch', patchId: 'p1', taskKey: 'local:1', summary: 's', fileCount: 1, unblocks: 0, since: null }],
      [{ id: 'p1', taskKey: 'local:1', branch: 'feat/a b', summary: 's', fileCount: 1 }],
    );
    expect(firstAction(now).path).toBe('/review/changes?branch=feat%2Fa%20b');
  });

  it('does not need the patch in toReview (null branch, beyond the cap)', () => {
    const now = withNeeds(
      [{ kind: 'patch', patchId: 'gone', taskKey: 'local:1', summary: 's', fileCount: 1, unblocks: 0, since: null }],
      [{ id: 'gone', taskKey: 'local:1', branch: null, summary: 's', fileCount: 1 }],
    );
    expect(firstAction(now).path).toBe('/review/changes?task=local%3A1');
    const nullBranch = withNeeds(
      [{ kind: 'patch', patchId: 'p1', taskKey: 'local:1', summary: 's', fileCount: 1, unblocks: 0, since: null }],
      [{ id: 'p1', taskKey: 'local:1', branch: null, summary: 's', fileCount: 1 }],
    );
    expect(firstAction(nullBranch).path).toBe('/review/changes?task=local%3A1');
  });

  it('opens a task in review on its Board card', () => {
    const now = withNeeds([{ kind: 'taskInReview', taskKey: 'local:2', title: 't', unblocks: 0, since: null }]);
    expect(firstAction(now)).toEqual({ path: '/board?task=local%3A2', dock: null });
  });

  it('uses only the first item', () => {
    expect(firstAction(mockNow).path).toBe('/review/changes?branch=12-add-task-tracking');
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
