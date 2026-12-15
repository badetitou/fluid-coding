import { describe, expect, it } from 'vitest';
import type { SessionTrace, TraceSpan } from '@fluid-coding/contracts';
import {
  activityGroups,
  hasOpenSpans,
  hasTiming,
  noTiming,
  sessionIdFromParams,
  sessionState,
  subAgentName,
  timeLabel,
  verbFor,
} from './model';

const span = (id: string, over: Partial<TraceSpan> = {}): TraceSpan => ({
  spanId: id, parentSpanId: null, traceId: 't', conversationId: 'c', sessionId: 'c', operation: 'execute_tool',
  name: 'Read', agentName: 'Builder', providerName: 'p', startMs: 1_700_000_000_000, endMs: 1_700_000_000_500,
  durationMs: 500, tokens: null, errorType: null, toolName: 'Read', toolCallId: null, contentRef: 'a.ts',
  attributes: [], agentId: null, agentVersion: null, agentDescription: null, requestModel: null, responseModel: null,
  finishReasons: [], toolType: null, skillName: null, skillSourceUri: null, cost: null, ...over,
});
const transcript = { attributes: [{ key: 'fluid.source', value: 'transcript' }], startMs: 1, endMs: 1, durationMs: 0 };
const trace = (spans: TraceSpan[]): SessionTrace => ({
  sessions: [{ id: 'c', title: 'T', agent: 'Builder', provider: 'p', conversationId: 'c', startMs: 0, endMs: 0 }],
  spans,
});

describe('activity model', () => {
  it('maps names to verbs', () => {
    expect(verbFor('Read')).toBe('read');
    expect(verbFor('mcp__fluid__delegate')).toBe('delegated to');
    expect(verbFor('custom_thing')).toBe('custom thing');
  });
  it('names a sub-agent from the delegate member', () => {
    expect(subAgentName({ summary: '{"member":"reviewer","task":"x' })).toBe('reviewer');
    expect(subAgentName({ summary: 'coder: fix it' })).toBe('coder');
    expect(subAgentName({ summary: 'plain' })).toBe('Sub-agent');
  });
  it('groups tool calls under their chat span with real times', () => {
    const groups = activityGroups(trace([
      span('chat1', { operation: 'chat', name: 'Do it', toolName: null }),
      span('a', { parentSpanId: 'chat1' }),
      span('b', { parentSpanId: 'chat1', errorType: 'tool_error', startMs: 1_700_000_001_000 }),
    ]));
    expect(groups).toHaveLength(1);
    expect(groups[0]?.prompt).toBe('Do it');
    expect(groups[0]?.rows.map((r) => [r.id, r.status, r.agent])).toEqual([['a', 'done', 'Builder'], ['b', 'failed', 'Builder']]);
    expect(groups[0]?.rows[0]?.startMs).toBe(1_700_000_000_000);
    expect(noTiming(groups)).toBe(false);
  });
  it('groups a chat that sits under a run wrapper, without listing the wrapper as a row', () => {
    const groups = activityGroups(trace([
      span('run', { operation: 'invoke_agent', toolName: null, name: 'Run', attributes: [{ key: 'fluid.source', value: 'run' }] }),
      span('chat1', { parentSpanId: 'run', operation: 'chat', name: 'Refactor', toolName: null }),
      span('a', { parentSpanId: 'chat1' }),
    ]));
    expect(groups.map((g) => g.prompt)).toEqual(['Refactor']);
    expect(groups[0]?.rows.map((r) => r.id)).toEqual(['a']);
  });
  it('finds a chat several levels below a run wrapper', () => {
    const groups = activityGroups(trace([
      span('run', { operation: 'invoke_agent', toolName: null, name: 'Run', attributes: [{ key: 'fluid.source', value: 'run' }] }),
      span('mid', { parentSpanId: 'run', operation: 'message', toolName: null }),
      span('chat1', { parentSpanId: 'mid', operation: 'chat', name: 'Deep', toolName: null }),
      span('a', { parentSpanId: 'chat1' }),
    ]));
    expect(groups.map((g) => g.prompt)).toEqual(['Deep']);
    expect(groups[0]?.rows.map((r) => r.id)).toEqual(['a']);
  });
  it('opens a lane for an invoke_agent and names its agent', () => {
    const rows = activityGroups(trace([
      span('chat1', { operation: 'chat', name: 'p', toolName: null }),
      span('s', { parentSpanId: 'chat1', operation: 'invoke_agent', toolName: null, agentName: 'coder', startMs: 1_700_000_000_100 }),
      span('c', { parentSpanId: 's', agentName: 'coder', startMs: 1_700_000_000_200 }),
      span('e', { parentSpanId: 'chat1', startMs: 1_700_000_000_900 }),
    ]))[0]?.rows ?? [];
    expect(rows.map((r) => [r.id, r.depth, r.agent])).toEqual([['s', 0, 'Builder'], ['c', 1, 'coder'], ['e', 0, 'Builder']]);
    expect(rows[1]?.lanes[1]).toEqual({ lane: 1, start: true, end: true });
    expect(rows[0]?.lanes[0]).toEqual({ lane: 0, start: true, end: false });
  });
  it('shows transcript spans without time and says so', () => {
    const groups = activityGroups(trace([
      span('chat1', { operation: 'chat', name: 'p', toolName: null, ...transcript }),
      span('t1', { parentSpanId: 'chat1', ...transcript }),
      span('t2', { parentSpanId: 'chat1', operation: 'invoke_agent', toolName: null, contentRef: 'coder: go', ...transcript }),
      span('t3', { parentSpanId: 't2', ...transcript }),
    ]));
    expect(hasTiming(span('x', transcript))).toBe(false);
    const stamped = { ...transcript, startMs: 1_700_000_000_000, attributes: [...transcript.attributes, { key: 'fluid.timing', value: 'no-end' }] };
    expect(hasTiming(span('y', stamped))).toBe(true);
    expect(groups[0]?.startMs).toBeNull();
    expect(groups[0]?.rows.map((r) => r.startMs)).toEqual([null, null, null]);
    expect(groups[0]?.rows[2]?.agent).toBe('coder');
    expect(noTiming(groups)).toBe(true);
  });
  it('collects calls with no chat above them last', () => {
    const groups = activityGroups(trace([span('lone')]));
    expect(groups.map((g) => g.prompt)).toEqual(['Other activity']);
  });
  it('derives the state and open spans', () => {
    const open = trace([span('o', { endMs: 0 })]);
    expect(hasOpenSpans(open)).toBe(true);
    expect(hasOpenSpans(trace([span('d')]))).toBe(false);
    expect(sessionState([], false)).toBe('Done');
    expect(sessionState([], true)).toBe('Working');
    expect(sessionState(activityGroups(open), false)).toBe('Working');
    expect(sessionState(activityGroups(trace([span('f', { errorType: 'x' })])), false)).toBe('Failed');
  });
  it('labels a time only when there is one', () => {
    expect(timeLabel(null)).toBeNull();
    expect(timeLabel(1_700_000_000_000)).not.toBeNull();
  });
  it('reads the first safe session id', () => {
    expect(sessionIdFromParams(new URLSearchParams('ids=a1,b2'))).toBe('a1');
    expect(sessionIdFromParams(new URLSearchParams('ids=../x'))).toBeNull();
    expect(sessionIdFromParams(new URLSearchParams(''))).toBeNull();
  });
});
