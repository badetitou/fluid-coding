import { describe, expect, it } from 'vitest';
import type { ChatSessionSummary } from '@fluid-coding/contracts';
import {
  condensedTitle, formatRunTime, historyBeamRuns, historyNeedsRefresh, isLiveRun, issueLabelOf, runSeconds,
} from './historyModel';

const summary = (id: string, running: boolean) => ({ id, running });
const listed = (running: boolean): ChatSessionSummary => ({
  id: 'chat-1', title: 'Chat', updatedAt: '2026-01-02', taskKey: 'local:1', agent: 'claude',
  turnCount: 1, running, runState: running ? 'running' : 'idle',
  lastMessageTail: '',
  lastRunTools: { total: 0, searches: 0, edits: 0 }, lastRunSteps: [],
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

describe('history row text', () => {
  it('reads the issue number from the task key', () => {
    expect(issueLabelOf('github:badetitou/fluid-coding#314')).toBe('#314');
    expect(issueLabelOf('local:12')).toBe('#12');
    expect(issueLabelOf('local')).toBeNull();
  });

  it('drops the task intake prefix from a title', () => {
    expect(condensedTitle('Implement task github:badetitou/fluid-coding#313 — Persist settings'))
      .toBe('Persist settings');
    expect(condensedTitle('Remove the code panel')).toBe('Remove the code panel');
  });
});

describe('run time', () => {
  it('measures a run from its start to its end', () => {
    expect(runSeconds('2026-12-01T10:00:00Z', '2026-12-01T10:01:42Z')).toBe(102);
  });

  it('is unknown without a start or when the clock runs backwards', () => {
    expect(runSeconds(undefined, '2026-12-01T10:00:00Z')).toBeNull();
    expect(runSeconds('2026-12-01T10:05:00Z', '2026-12-01T10:00:00Z')).toBeNull();
  });

  it('formats seconds and minutes for a row', () => {
    expect(formatRunTime(18)).toBe('18s');
    expect(formatRunTime(120)).toBe('2m');
    expect(formatRunTime(102)).toBe('1m 42s');
  });

  it('treats waiting as live', () => {
    expect(isLiveRun('waiting')).toBe(true);
    expect(isLiveRun('failed')).toBe(false);
  });
});
