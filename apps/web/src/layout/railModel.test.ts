import type { NeedsYouItem, Now } from '@fluid-coding/contracts';
import { describe, expect, it, vi } from 'vitest';
import { actionFor, capCount, itemText, railFacts, railStatus, runningLabel, truncate, waitingLabel, dispatchAction } from './railModel';
import { navTarget } from '../pages/now/model';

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
    expect(railFacts(nowWith(['running', 'idle', 'running'], [question, patch]))).toEqual({ running: 2, waiting: 2, asking: true, first: question });
    expect(railFacts(null)).toEqual({ running: 0, waiting: 0, asking: false, first: null });
  });
  it('flags a waiting question only, not a patch or a task in review', () => {
    expect(railFacts(nowWith([], [patch, review])).asking).toBe(false);
    expect(railFacts(nowWith([], [patch, question])).asking).toBe(true);
    expect(railFacts(nowWith([], [])).asking).toBe(false);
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
    expect(actionFor(patch)).toEqual({ action: 'open', label: 'Open' });
    expect(actionFor(review).action).toBe('open');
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
  const spies = () => ({ handoff: vi.fn(), navigate: vi.fn() });
  it('hands a question off to its conversation', () => {
    const d = spies();
    dispatchAction('answer', question, d);
    expect(d.handoff).toHaveBeenCalledWith({ conversationId: (question as { sessionId: string }).sessionId });
    expect(d.navigate).not.toHaveBeenCalled();
  });
  it('opens a patch on its task in Review, even without a branch', () => {
    const d = spies();
    dispatchAction('open', patch, d);
    expect(d.navigate).toHaveBeenCalledWith('/review/changes?task=t');
    expect(d.handoff).not.toHaveBeenCalled();
  });
  it('opens a patch on its branch when toReview knows it, like the first action', () => {
    const d = spies();
    const now = { toReview: { patches: { count: 1, items: [{ id: 'p', taskKey: 't', branch: 'feat/x', summary: 's', fileCount: 1 }] } } } as unknown as Now;
    dispatchAction('open', patch, d, now);
    expect(d.navigate).toHaveBeenCalledWith('/review/changes?branch=feat%2Fx');
    expect(d.navigate.mock.calls[0]?.[0]).toBe(navTarget(patch, now).path);
  });
  it('opens a task in review on its Board card', () => {
    const d = spies();
    dispatchAction('open', review, d);
    expect(d.navigate).toHaveBeenCalledWith('/board?task=t');
  });
  it('gives the rail and the first-action redirect the same path for the same item', () => {
    for (const item of [question, patch, review]) {
      const d = spies();
      dispatchAction(actionFor(item).action, item, d);
      const rail = d.navigate.mock.calls[0]?.[0] as string | undefined;
      if (item.kind !== 'question') expect(rail).toBe(navTarget(item).path);
    }
  });
});
