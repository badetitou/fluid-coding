import type { GraphNode, SessionGraph, TokenUsage } from '@fluid-coding/contracts';

/** Pure layout of the run timeline: bar positions, time scale, nested rows and search. */

export type TimelineMode = 'time' | 'tokens';

export const AGENT_HEIGHT = 26;
export const CALL_HEIGHT = 9;
const CALL_GAP = 3;
const ROW_GAP = 8;
const MAX_SUBLANES = 4;

export interface TimelineBar {
  id: string;
  label: string;
  kind: 'agent' | 'call';
  /** ms from the start of the run. */
  startMs: number;
  durationMs: number;
  tokens: number;
  top: number;
  height: number;
  /** Percent of the visible domain; already clipped to it. */
  left: number;
  width: number;
  /** 0..1 share of the heaviest bar's tokens, for the Tokens mode shading. */
  weight: number;
  error: boolean;
  /** False when the search is active and this bar does not match. */
  match: boolean;
}

export interface TimelineTick {
  label: string;
  left: number;
}

export interface TimelineLayout {
  bars: TimelineBar[];
  ticks: TimelineTick[];
  height: number;
  domain: Domain;
  totalMs: number;
  totalTokens: number;
  /** The graph has spans, but none with a duration: a run rebuilt from a transcript. */
  noTiming: boolean;
}

export interface Domain {
  from: number;
  to: number;
}

const AGENT_KINDS = new Set(['session', 'subagent']);

export function tokenTotal(tokens: TokenUsage | null): number {
  return tokens ? tokens.input + tokens.output : 0;
}

export function formatTokens(count: number): string {
  if (count < 1000) return String(count);
  if (count < 1_000_000) return `${(count / 1000).toFixed(1)}K`;
  return `${(count / 1_000_000).toFixed(1)}M`;
}

/** 0, 30s, 1m, 1m 30s: axis labels and the summary line. */
export function formatClock(ms: number): string {
  const seconds = Math.round(ms / 1000);
  if (seconds < 60) return seconds === 0 ? '0' : `${seconds}s`;
  const minutes = Math.floor(seconds / 60);
  const rest = seconds % 60;
  return rest === 0 ? `${minutes}m` : `${minutes}m ${rest}s`;
}

/** Durations under a second keep their milliseconds. */
export function formatSpan(ms: number): string {
  return ms < 1000 ? `${Math.round(ms)}ms` : formatClock(ms);
}

const TICK_STEPS_MS = [100, 200, 500, 1000, 2000, 5000, 10_000, 15_000, 30_000, 60_000, 120_000, 300_000, 600_000, 1_800_000, 3_600_000];

export function axisTicks(domain: Domain, maxTicks = 6): TimelineTick[] {
  const length = domain.to - domain.from;
  if (length <= 0) return [];
  const step = TICK_STEPS_MS.find((candidate) => length / candidate <= maxTicks) ?? 3_600_000;
  const ticks: TimelineTick[] = [];
  for (let at = Math.ceil(domain.from / step) * step; at <= domain.to; at += step) {
    ticks.push({ label: step < 1000 ? formatSpan(at) : formatClock(at), left: ((at - domain.from) / length) * 100 });
  }
  return ticks;
}

interface Raw {
  node: GraphNode;
  agent: boolean;
  startMs: number;
  durationMs: number;
  /** The nearest agent that owns this node (itself for an agent). */
  owner: string;
}

/** A session's bar covers its recorded wall time and every node of that session, so no child sticks out. */
function wallDuration(node: GraphNode, graph: SessionGraph): number {
  if (node.kind !== 'session') return node.durationMs;
  const session = graph.sessions.find((candidate) => candidate.id === node.sessionId);
  const wall = session ? session.endMs - session.startMs : 0;
  const reach = graph.nodes
    // Session nodes hold a summed duration, so only the calls and turns of the session extend it.
    .filter((other) => other.kind !== 'session' && other.sessionId === node.sessionId)
    .reduce((latest, other) => Math.max(latest, other.startMs + other.durationMs - node.startMs), 0);
  const base = wall > 0 ? wall : node.durationMs;
  return Math.max(base, reach);
}

function collect(graph: SessionGraph): { raws: Raw[]; origin: number } {
  const byId = new Map(graph.nodes.map((node) => [node.id, node]));
  const ownerOf = (node: GraphNode): string => {
    const seen = new Set<string>();
    let cursor: GraphNode | undefined = node;
    while (cursor && !seen.has(cursor.id)) {
      if (AGENT_KINDS.has(cursor.kind)) return cursor.id;
      seen.add(cursor.id);
      cursor = cursor.parentId ? byId.get(cursor.parentId) : undefined;
    }
    return '';
  };
  const origin = graph.nodes.reduce((least, node) => Math.min(least, node.startMs), Number.POSITIVE_INFINITY);
  const raws = graph.nodes
    .filter((node) => node.kind !== 'tool')
    .map((node) => ({
      node,
      agent: AGENT_KINDS.has(node.kind),
      startMs: node.startMs - origin,
      durationMs: wallDuration(node, graph),
      owner: ownerOf(node),
    }));
  return { raws, origin };
}

function overlaps(taken: Domain[], from: number, to: number): boolean {
  return taken.some((span) => from < span.to && span.from < to);
}

/** Agents sit one row below their parent; one that would overlap a bar already in its row drops a row. */
function agentRows(agents: Raw[], byId: Map<string, Raw>): Map<string, number> {
  const rows = new Map<string, number>();
  const taken = new Map<number, Domain[]>();
  const depthOf = (raw: Raw): number => {
    let depth = 0;
    let parent = raw.node.parentId ? byId.get(raw.node.parentId) : undefined;
    while (parent && depth < agents.length) {
      depth += 1;
      parent = parent.node.parentId ? byId.get(parent.node.parentId) : undefined;
    }
    return depth;
  };
  const sorted = [...agents].sort(
    (a, b) => a.startMs - b.startMs || depthOf(a) - depthOf(b),
  );
  for (const agent of sorted) {
    const parent = agent.node.parentId ? byId.get(agent.node.parentId) : undefined;
    const parentOwner = parent ? byId.get(parent.owner) : undefined;
    let row = parentOwner && rows.has(parentOwner.node.id) ? (rows.get(parentOwner.node.id) ?? 0) + 1 : 0;
    const to = agent.startMs + Math.max(agent.durationMs, 1);
    while (overlaps(taken.get(row) ?? [], agent.startMs, to)) row += 1;
    taken.set(row, [...(taken.get(row) ?? []), { from: agent.startMs, to }]);
    rows.set(agent.node.id, row);
  }
  return rows;
}

function ownTokens(raw: Raw, raws: Raw[]): number {
  const own = tokenTotal(raw.node.tokens);
  if (!raw.agent || own > 0) return own;
  return raws.reduce((sum, other) => (other.owner === raw.node.id && !other.agent ? sum + tokenTotal(other.node.tokens) : sum), 0);
}

export function matchesQuery(label: string, query: string): boolean {
  const needle = query.trim().toLowerCase();
  return needle === '' || label.toLowerCase().includes(needle);
}

export function domainFor(layoutTotal: number, zoomId: string | null, bars: { id: string; startMs: number; durationMs: number }[]): Domain {
  const target = zoomId ? bars.find((bar) => bar.id === zoomId) : undefined;
  if (!target || target.durationMs <= 0) return { from: 0, to: Math.max(layoutTotal, 1) };
  const pad = target.durationMs * 0.04;
  return { from: Math.max(0, target.startMs - pad), to: Math.min(layoutTotal, target.startMs + target.durationMs + pad) };
}

export function buildTimeline(graph: SessionGraph, options: { zoomId: string | null; query: string }): TimelineLayout {
  const { raws } = collect(graph);
  const empty: TimelineLayout = { bars: [], ticks: [], height: 0, domain: { from: 0, to: 1 }, totalMs: 0, totalTokens: 0, noTiming: false };
  if (raws.length === 0) return empty;
  const totalMs = raws.reduce((end, raw) => Math.max(end, raw.startMs + raw.durationMs), 0);
  // Judged on the recorded node durations, not the stretched bars: a transcript run has none.
  if (totalMs <= 0 || graph.nodes.every((node) => node.durationMs === 0)) return { ...empty, noTiming: true };

  const byId = new Map(raws.map((raw) => [raw.node.id, raw]));
  const rows = agentRows(raws.filter((raw) => raw.agent), byId);
  const rowCount = Math.max(0, ...rows.values()) + 1;
  const sublanes = Array.from({ length: rowCount }, () => [] as Domain[][]);
  const placed = raws.map((raw) => {
    const row = rows.get(raw.owner) ?? 0;
    if (raw.agent) return { raw, row, lane: -1 };
    const lanes = (sublanes[row] ??= []);
    const end = raw.startMs + Math.max(raw.durationMs, 1);
    let lane = lanes.findIndex((taken) => !overlaps(taken, raw.startMs, end));
    if (lane === -1) lane = Math.min(lanes.length, MAX_SUBLANES - 1);
    (lanes[lane] ??= []).push({ from: raw.startMs, to: end });
    return { raw, row, lane };
  });
  const rowTop: number[] = [];
  let cursor = 0;
  for (let row = 0; row < rowCount; row += 1) {
    rowTop.push(cursor);
    cursor += AGENT_HEIGHT + (sublanes[row]?.length ?? 0) * (CALL_HEIGHT + CALL_GAP) + ROW_GAP;
  }

  const domain = domainFor(totalMs, options.zoomId, raws.map((raw) => ({ id: raw.node.id, startMs: raw.startMs, durationMs: raw.durationMs })));
  const length = domain.to - domain.from;
  const tokens = new Map(raws.map((raw) => [raw.node.id, ownTokens(raw, raws)]));
  const heaviest = Math.max(1, ...tokens.values());
  const bars: TimelineBar[] = [];
  for (const { raw, row, lane } of placed) {
    const start = Math.max(raw.startMs, domain.from);
    const end = Math.min(raw.startMs + raw.durationMs, domain.to);
    if (end < start || (end === start && raw.durationMs > 0)) continue;
    const count = tokens.get(raw.node.id) ?? 0;
    bars.push({
      id: raw.node.id,
      label: raw.node.label,
      kind: raw.agent ? 'agent' : 'call',
      startMs: raw.startMs,
      durationMs: raw.durationMs,
      tokens: count,
      top: (rowTop[row] ?? 0) + (raw.agent ? 0 : AGENT_HEIGHT + CALL_GAP + lane * (CALL_HEIGHT + CALL_GAP)),
      height: raw.agent ? AGENT_HEIGHT : CALL_HEIGHT,
      left: ((start - domain.from) / length) * 100,
      width: ((end - start) / length) * 100,
      weight: count / heaviest,
      error: raw.node.errorType !== null,
      match: matchesQuery(raw.node.label, options.query),
    });
  }
  // Calls carry the tokens; an agent span may already hold their sum, so agents only count when no call does.
  const sumOf = (agent: boolean) =>
    raws.reduce((sum, raw) => (raw.node.kind !== 'session' && raw.agent === agent ? sum + tokenTotal(raw.node.tokens) : sum), 0);
  const totalTokens = sumOf(false) || sumOf(true);
  return { bars, ticks: axisTicks(domain), height: Math.max(0, cursor - ROW_GAP), domain, totalMs, totalTokens, noTiming: false };
}

/** The title of the run: the first selected session, with a count of the others. */
export function runTitle(graph: SessionGraph): string {
  const [first, ...rest] = graph.sessions;
  if (!first) return 'Run';
  return rest.length ? `${first.title} +${rest.length}` : first.title;
}
