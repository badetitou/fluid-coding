import { describe, expect, it } from 'vitest';
import type { ChatSessionSummary } from '@fluid-coding/contracts';
import { historyBeamRuns, historyNeedsRefresh } from './historyModel';

const summary = (id: string, running: boolean) => ({ id, running });
const listed = (running: boolean): ChatSessionSummary => ({
  id: 'chat-1', title: 'Chat', updatedAt: '2026-01-02', taskKey: 'local:1', agent: 'claude',
  turnCount: 1, running, runState: running ? 'running' : 'idle',
});

describe('historyBeamRuns', () => {
  it('beams the open conversation while its live turn runs', () => {
    expect(historyBeamRuns(summary('a', false), 'a', true)).toBe(true);
  });

  it('beams every conversation the list still marks running, not just the open one', () => {
    expect(historyBeamRuns(summary('b', true), 'a', false)).toBe(true);
    expect(historyBeamRuns(summary('b', true), null, false)).toBe(true);
  });

  it('stops once the conversation settles', () => {
    expect(historyBeamRuns(summary('a', false), 'a', false)).toBe(false);
    expect(historyBeamRuns(summary('b', false), 'a', true)).toBe(false);
  });

  it('never beams an idle conversation when nothing is open', () => {
    expect(historyBeamRuns(summary('a', false), null, true)).toBe(false);
  });
});

describe('historyNeedsRefresh', () => {
  it('re-reads the list while any conversation, open or background, is writing', () => {
    expect(historyNeedsRefresh([listed(false), listed(true)], false)).toBe(true);
    expect(historyNeedsRefresh([], true)).toBe(true);
  });

  it('stops polling once everything has settled', () => {
    expect(historyNeedsRefresh([listed(false), listed(false)], false)).toBe(false);
  });
});
