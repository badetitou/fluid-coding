import type { SessionTrace, TraceSpan } from '@fluid-coding/contracts';

/** How a row reads: failed shows in red, running pulses. */
export type RowStatus = 'running' | 'failed' | 'done';

/** One vertical line of the rail on a row. `start`/`end` mean the line begins or stops at the dot. */
export interface RailLane {
  lane: number;
  start: boolean;
  end: boolean;
}

export interface ActivityRow {
  id: string;
  /** 0 for the chat agent, 1 and more for a sub-agent's own run. */
  depth: number;
  agent: string;
  verb: string;
  object: string;
  status: RowStatus;
  /** The span's error type, quoted in red when the call failed. */
  failure: string | null;
  /** Start of the span; null when the run recorded no timing (a transcript span). */
  startMs: number | null;
  lanes: RailLane[];
}

export interface ActivityGroup {
  id: string;
  prompt: string;
  startMs: number | null;
  rows: ActivityRow[];
}

/** Written by the server on a span rebuilt from the transcript; those spans carry order only. */
const TRANSCRIPT_SOURCE = 'fluid.source';
const TIMING = 'fluid.timing';
const OTHER_GROUP = 'Other activity';

const VERBS: Record<string, string> = {
  read: 'read',
  edit: 'edited',
  multiedit: 'edited',
  write: 'wrote',
  bash: 'ran',
  grep: 'searched',
  glob: 'listed',
  webfetch: 'fetched',
  websearch: 'searched the web for',
  task: 'started a sub-agent for',
  agent: 'started a sub-agent for',
  subagent: 'started a sub-agent for',
  delegate: 'delegated to',
};

/** The call name as a past-tense verb; an unknown or prefixed MCP name stays readable. */
export function verbFor(name: string): string {
  const key = name.toLowerCase();
  const direct = VERBS[key];
  if (direct) return direct;
  const tail = key.split(/__|[\s:.]/).pop() ?? key;
  return VERBS[tail] ?? tail.replaceAll('_', ' ');
}

/** The sub-agent's name: the member a delegate call names, else a generic label. */
export function subAgentName(tool: { summary: string }): string {
  const text = tool.summary.trim();
  const member = /"member"\s*:\s*"([^"]+)/.exec(text)?.[1] ?? /^([\w.-]+):\s/.exec(text)?.[1];
  return member ?? 'Sub-agent';
}

/** True when the span has a real clock: recorded telemetry, or a transcript call with a stored time. */
export function hasTiming(span: TraceSpan): boolean {
  if (span.startMs <= 0) return false;
  const rebuilt = span.attributes.some((attribute) => attribute.key === TRANSCRIPT_SOURCE);
  // A rebuilt span has a real clock only when it carries the timing marker (#398).
  return !rebuilt || span.attributes.some((attribute) => attribute.key === TIMING);
}

/** A span the run has not closed yet: recorded timing with no usable end. */
function isOpen(span: TraceSpan): boolean {
  return hasTiming(span) && (span.endMs <= 0 || span.endMs < span.startMs);
}

function statusOf(span: TraceSpan): RowStatus {
  return span.errorType ? 'failed' : isOpen(span) ? 'running' : 'done';
}

interface Flat {
  span: TraceSpan;
  depth: number;
  agent: string;
}

type Children = Map<string | null, TraceSpan[]>;

/** Walks the tree under `parent`: tool calls and sub-agents are rows, any other span (a model turn,
 *  a run wrapper) is passed through. A sub-agent's calls sit one lane deeper and carry its name. */
function walk(children: Children, parent: string, depth: number, agent: string, out: Flat[]): void {
  for (const span of children.get(parent) ?? []) {
    if (span.operation === 'execute_tool' || span.operation === 'invoke_agent') {
      out.push({ span, depth, agent });
    }
    if (span.operation === 'invoke_agent') {
      const own = span.attributes.some((attribute) => attribute.key === TRANSCRIPT_SOURCE)
        ? subAgentName({ summary: span.contentRef ?? '' })
        : (span.agentName ?? 'Sub-agent');
      walk(children, span.spanId, depth + 1, own, out);
    } else {
      walk(children, span.spanId, depth, agent, out);
    }
  }
}

function rowsOf(flat: Flat[]): ActivityRow[] {
  return flat.map(({ span, depth, agent }, index) => {
    const prev = flat[index - 1]?.depth ?? -1;
    const next = flat[index + 1]?.depth ?? -1;
    const named = span.name !== span.toolName ? span.name : '';
    return {
      id: span.spanId,
      depth,
      agent,
      verb: span.operation === 'invoke_agent' ? 'started a sub-agent for' : verbFor(span.toolName ?? span.name),
      object: (span.contentRef ?? named).trim(),
      status: statusOf(span),
      failure: span.errorType,
      startMs: hasTiming(span) ? span.startMs : null,
      lanes: Array.from({ length: depth + 1 }, (_, lane) => ({ lane, start: lane > prev, end: lane > next })),
    };
  });
}

/** The trace as groups: one per top-level `chat` span (its name is the prompt), holding the calls
 *  beneath it in start order. Calls with no chat above them go in a last "Other activity" group. */
export function activityGroups(trace: SessionTrace): ActivityGroup[] {
  const byStart = [...trace.spans].sort((a, b) => a.startMs - b.startMs);
  const known = new Set(byStart.map((span) => span.spanId));
  const children: Children = new Map();
  for (const span of byStart) {
    const parent = span.parentSpanId && known.has(span.parentSpanId) ? span.parentSpanId : null;
    children.set(parent, [...(children.get(parent) ?? []), span]);
  }
  const fallback = trace.sessions[0]?.agent ?? 'Agent';
  const groups: ActivityGroup[] = [];
  const orphans: Flat[] = [];
  const visit = (span: TraceSpan): boolean => {
    if (span.operation === 'chat') {
      const flat: Flat[] = [];
      walk(children, span.spanId, 0, span.agentName ?? fallback, flat);
      groups.push({
        id: span.spanId,
        prompt: span.name,
        startMs: hasTiming(span) ? span.startMs : null,
        rows: rowsOf(flat),
      });
      return true;
    }
    return false;
  };
  const roots = children.get(null) ?? [];
  // True when a chat sits anywhere below the span, however many other spans lie between.
  const holdsChat = (spanId: string): boolean =>
    (children.get(spanId) ?? []).some((child) => child.operation === 'chat' || holdsChat(child.spanId));
  const find = (list: TraceSpan[]): void => {
    for (const span of list) {
      if (visit(span)) continue;
      // A run wrapper (an invoke_agent that holds chat spans) is not a row: its chats are the groups.
      if (span.operation === 'invoke_agent' && holdsChat(span.spanId)) {
        find(children.get(span.spanId) ?? []);
        continue;
      }
      if (span.operation === 'execute_tool' || span.operation === 'invoke_agent') {
        orphans.push({ span, depth: 0, agent: span.agentName ?? fallback });
        walk(children, span.spanId, span.operation === 'invoke_agent' ? 1 : 0, span.agentName ?? fallback, orphans);
      } else {
        find(children.get(span.spanId) ?? []);
      }
    }
  };
  find(roots);
  if (orphans.length > 0) groups.push({ id: 'other', prompt: OTHER_GROUP, startMs: null, rows: rowsOf(orphans) });
  return groups.filter((group) => group.rows.length > 0);
}

/** True when any span is still open, so the view keeps refreshing. */
export function hasOpenSpans(trace: SessionTrace): boolean {
  return trace.spans.some(isOpen);
}

/** No span of the run carries real timing: the whole view comes from the stored transcript. */
export function noTiming(groups: readonly ActivityGroup[]): boolean {
  return groups.length > 0 && groups.every((group) => group.rows.every((row) => row.startMs === null));
}

export type SessionState = 'Working' | 'Failed' | 'Done';

export function sessionState(groups: readonly ActivityGroup[], pending: boolean): SessionState {
  if (pending || groups.some((group) => group.rows.some((row) => row.status === 'running'))) return 'Working';
  return groups.at(-1)?.rows.some((row) => row.status === 'failed') ? 'Failed' : 'Done';
}

/** A recorded start time for display; null for a span without timing. */
export function timeLabel(startMs: number | null): string | null {
  if (startMs === null) return null;
  const date = new Date(startMs);
  return Number.isNaN(date.getTime()) ? null : date.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit', second: '2-digit' });
}

export function sessionIdFromParams(params: URLSearchParams): string | null {
  const first = (params.get('ids') ?? '').split(',')[0]?.trim();
  return first && /^[\w.-]+$/.test(first) ? first : null;
}
