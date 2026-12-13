import type { ChatSessionSummary } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import { hasLiveRun, onRunsMayHaveChanged, runAgentLabel, taskRuns, type TaskRun } from './taskRun';

const summary = (
  id: string,
  taskKey: string,
  updatedAt: string,
  runState: ChatSessionSummary['runState'],
): ChatSessionSummary => ({
  id,
  title: id,
  updatedAt,
  taskKey,
  agent: 'fluid',
  turnCount: 1,
  running: runState === 'running' || runState === 'waiting',
  runState,
  lastMessageTail: '',
  lastRunTools: { total: 0, searches: 0, edits: 0 },
  lastRunSteps: [],
});

const noTools = { total: 0, searches: 0, edits: 0 };
const run = (state: TaskRun['state']): TaskRun => ({
  state, conversationId: 'x', agent: 'fluid', tail: '', tools: noTools, steps: [],
});

describe('taskRuns', () => {
  it('shows the newest conversation of each task and hides idle ones', () => {
    const runs = taskRuns([
      summary('old-failed', 'local:1', '2026-12-01T09:00:00Z', 'failed'),
      summary('new-waiting', 'local:1', '2026-12-01T10:00:00Z', 'waiting'),
      summary('new-idle', 'local:2', '2026-12-01T10:00:00Z', 'idle'),
      summary('old-running', 'local:2', '2026-12-01T09:00:00Z', 'running'),
      summary('failed', 'local:3', '2026-12-01T08:00:00Z', 'failed'),
    ]);
    expect(runs).toEqual({
      'local:1': { state: 'waiting', conversationId: 'new-waiting', agent: 'fluid', tail: '', startedAt: undefined, tools: noTools, steps: [] },
      'local:3': { state: 'failed', conversationId: 'failed', agent: 'fluid', tail: '', startedAt: undefined, tools: noTools, steps: [] },
    });
  });

  it('keeps the last message of an idle conversation as a finished run, and drops an empty one', () => {
    const done = { ...summary('d', 'local:1', '2026-12-01T10:00:00Z', 'idle'), lastMessageTail: 'All green' };
    const runs = taskRuns([done, summary('e', 'local:2', '2026-12-01T10:00:00Z', 'idle')]);
    expect(runs['local:1']).toMatchObject({ state: 'finished', conversationId: 'd', tail: 'All green' });
    expect(runs['local:2']).toBeUndefined();
    expect(hasLiveRun(runs)).toBe(false);
  });

  it('carries the agent, the message tail and the start time for the card', () => {
    const live = { ...summary('a', 'local:1', '2026-12-01T10:00:00Z', 'running'), lastMessageTail: 'Reading the diff', lastRunStartedAt: '2026-12-01T10:00:00Z' };
    expect(taskRuns([live])['local:1']).toMatchObject({ agent: 'fluid', tail: 'Reading the diff', startedAt: '2026-12-01T10:00:00Z' });
  });

  it('carries the model, the tool counters and the timeline of the last run', () => {
    const steps = [{ label: 'read a.rs', at: '2026-12-01T10:00:05Z', kind: 'search' as const }];
    const live = {
      ...summary('a', 'local:1', '2026-12-01T10:00:00Z', 'running'),
      lastRunModel: 'claude-sonnet-4-5',
      lastRunTools: { total: 3, searches: 2, edits: 1 },
      lastRunSteps: steps,
    };
    expect(taskRuns([live])['local:1']).toMatchObject({
      model: 'claude-sonnet-4-5', tools: { total: 3, searches: 2, edits: 1 }, steps,
    });
  });

  it('reads again only while a run is moving', () => {
    expect(hasLiveRun({ a: run('failed') })).toBe(false);
    expect(hasLiveRun({ a: run('waiting') })).toBe(true);
    expect(hasLiveRun({})).toBe(false);
  });
});

describe('onRunsMayHaveChanged', () => {
  it('reloads on the work, dock and turn events and when the tab becomes visible, then unsubscribes', () => {
    const target = new EventTarget();
    const doc = Object.assign(new EventTarget(), { visibilityState: 'hidden' as DocumentVisibilityState });
    let reloads = 0;
    const off = onRunsMayHaveChanged(target, doc, () => { reloads += 1; });
    for (const name of ['fluid:task-work-started', 'fluid:agent-run-started', 'fluid:agent-turn-finished']) {
      target.dispatchEvent(new Event(name));
    }
    expect(reloads).toBe(3);
    doc.dispatchEvent(new Event('visibilitychange'));
    expect(reloads).toBe(3);
    doc.visibilityState = 'visible';
    doc.dispatchEvent(new Event('visibilitychange'));
    expect(reloads).toBe(4);
    off();
    target.dispatchEvent(new Event('fluid:agent-run-started'));
    doc.dispatchEvent(new Event('visibilitychange'));
    expect(reloads).toBe(4);
  });
});

describe('runAgentLabel', () => {
  it('names the provider, not the plugin id, and adds the model when known', () => {
    expect(runAgentLabel({ agent: 'claude-code', model: 'opus' })).toBe('Claude · opus');
    expect(runAgentLabel({ agent: 'codex' })).toBe('Codex');
    expect(runAgentLabel({ agent: 'my-agent' })).toBe('my-agent');
  });
});
