import type { ChatRunState, ChatSessionSummary, ReviewOption, ReviewState, Task } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import { parseReviewIntent, resolveIntent, reviewHref, scopeBar } from '../../layout/reviewScope';
import { taskRuns } from '../../lib/taskRun';
import { decisionPlan } from './model';

/** The journey of #206: Board card state → Review → Changes → decision, at the model layer. */
const task = {
  key: 'local:14',
  number: 14,
  title: 'Fix login redirect',
  source: 'local',
  status: 'in_review',
  branch: '14-fix-login-redirect',
  links: { symbols: [], cells: [], changes: [], pullRequests: [] },
} as unknown as Task;

const summary = (runState: ChatRunState): ChatSessionSummary => ({
  id: 'chat-14',
  title: task.title,
  updatedAt: '2026-12-01T10:00:00Z',
  taskKey: task.key,
  agent: 'fluid',
  turnCount: 1,
  running: runState === 'running' || runState === 'waiting',
  runState,
});

const taskOption: ReviewOption = {
  branch: task.branch ?? '',
  kind: 'task',
  path: '/repo/.fluid-coding/worktrees/14',
  taskKey: task.key,
  ahead: 1,
  current: false,
  deleteBlocker: null,
};

const reviewState: ReviewState = {
  active: { branch: taskOption.branch, path: taskOption.path ?? '', base: 'main', taskKey: task.key },
  options: [
    { branch: 'main', kind: 'main', path: '/repo', taskKey: null, ahead: null, current: false, deleteBlocker: null },
    taskOption,
  ],
};

describe('Board → Review → Changes → decision', () => {
  it('shows running, waiting and failed agent states on the card without the dock', () => {
    for (const state of ['running', 'waiting', 'failed'] as const) {
      expect(taskRuns([summary(state)])[task.key]).toEqual({ state, conversationId: 'chat-14' });
    }
    expect(taskRuns([summary('idle')])).toEqual({});
  });

  it('opens Review on the task link and names the reviewed task on Changes', () => {
    const href = reviewHref({ kind: 'task', value: task.key });
    expect(href).toBe('/review/changes?task=local%3A14');
    const intent = parseReviewIntent(href.slice(href.indexOf('?')));
    expect(resolveIntent(intent!, reviewState.options)).toEqual(taskOption);
    expect(scopeBar(reviewState, task.title).label).toBe('Reviewing #14 Fix login redirect');
  });

  it('decides next to the diff: merge locally or open the pull request on a forge project', () => {
    expect(decisionPlan(task, 3).integration).toEqual({ kind: 'merge' });
    expect(decisionPlan(task, 3, 'github').integration).toEqual({ kind: 'open', provider: 'github' });
    expect(decisionPlan(task, 0).blocked).toBe('Nothing to merge: no file changed');
  });
});
