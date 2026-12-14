import type { NeedsYouItem, Now } from '@fluid-coding/contracts';
import { describe, expect, it, vi } from 'vitest';
import { actionFor, capCount, itemText, railFacts, railStatus, runningLabel, truncate, waitingLabel, dispatchAction } from './railModel';

const agent = (runState: 'idle' | 'running' | 'waiting' | 'failed') => ({
  sessionId: 's', taskKey: 't', title: 'x', model: 'm', runState, questionPending: false, lastActivityAt: '',
});
const question: NeedsYouItem = { kind: 'question', sessionId: 's1', taskKey: 't', title: 'T', question: 'Which db?', unblocks: 1, since: null };
const patch: NeedsYouItem = { kind: 'patch', patchId: 'p', taskKey: 't', summary: 'Edit 2 files', fileCount: 2, unblocks: 0, since: null };
const review: NeedsYouItem = { kind: 'taskInReview', taskKey: 't', title: 'Task', unblocks: 0, since: null };

function nowWith(states: ('idle' | 'running')[], items: NeedsYouItem[]): Now {
  return { fleet: { count: states.length, items: states.map(agent) }, needsYou: { count: items.length, items } } as unknown as Now;
}

describe('rail model', () => {
  it('counts running agents and takes the first item', () => {
    expect(railFacts(nowWith(['running', 'idle', 'running'], [question, patch]))).toEqual({ running: 2, waiting: 2, first: question });
    expect(railFacts(null)).toEqual({ running: 0, waiting: 0, first: null });
  });
  it('caps counts', () => {
    expect(capCount(99)).toBe('99');
    expect(capCount(100)).toBe('99+');
    expect(runningLabel(1)).toBe('1 agent running');
    expect(waitingLabel(240)).toBe('99+ waiting on you');
  });
  it('truncates with an ellipsis and collapses whitespace', () => {
    expect(truncate('a\n b', 10)).toBe('a b');
    expect(truncate('abcdefghij', 5)).toBe('abcd…');
  });
  it('chooses one action per kind', () => {
    expect(actionFor(question).action).toBe('answer');
    expect(actionFor(patch)).toEqual({ action: 'openDock', label: 'Open' });
    expect(actionFor(review).action).toBe('openDock');
    expect(itemText(question)).toBe('Which db?');
    expect(itemText(patch)).toBe('Edit 2 files');
    expect(itemText(review)).toBe('Task');
  });
  it('derives the status', () => {
    const now = nowWith([], []);
    expect(railStatus(null, true, null)).toBe('loading');
    expect(railStatus(now, true, null)).toBe('ready');
    expect(railStatus(now, false, 'boom')).toBe('stale');
    expect(railStatus(null, false, 'boom')).toBe('unavailable');
  });
});

describe('truncate by code point', () => {
  it('never splits a surrogate pair', () => {
    const out = truncate('😀'.repeat(200), 80);
    expect(out).not.toMatch(/[\ud800-\udbff](?![\udc00-\udfff])/);
    expect(Array.from(out)).toHaveLength(80);
  });
});

describe('dispatchAction', () => {
  const spies = () => ({ handoff: vi.fn(), openDock: vi.fn() });
  it('hands a question off to its conversation', () => {
    const d = spies();
    dispatchAction('answer', question, d);
    expect(d.handoff).toHaveBeenCalledWith({ conversationId: (question as { sessionId: string }).sessionId });
    expect(d.openDock).not.toHaveBeenCalled();
  });
  it('opens the dock for patches and tasks in review', () => {
    const d = spies();
    dispatchAction('openDock', review, d);
    dispatchAction('answer', review, d);
    expect(d.openDock).toHaveBeenCalledTimes(2);
    expect(d.handoff).not.toHaveBeenCalled();
  });
});
