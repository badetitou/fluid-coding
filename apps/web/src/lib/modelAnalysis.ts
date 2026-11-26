import type {
  AnalysisBaseline,
  AnalysisDelta,
  DegreeRow,
  ModelAnalysis,
  UnusedRow,
} from '@fluid-coding/contracts';

// Presentation helpers for the Structure "Analysis" section. The numbers (cycles, degrees,
// unused entities) are computed by the Rust server; nothing here recomputes a graph.

/** Readable name of an entity key: the part after the last `#`, else the key itself. */
export function entityLabel(key: string): string {
  const tail = key.slice(key.lastIndexOf('#') + 1);
  return tail === '' ? key : tail;
}

/** Repo-relative file of an entity key (`repo::path#Name` → `path`), when the key carries one. */
export function keyFile(key: string): string {
  const withoutRepo = key.includes('::') ? key.slice(key.indexOf('::') + 2) : key;
  const hash = withoutRepo.indexOf('#');
  return hash === -1 ? withoutRepo : withoutRepo.slice(0, hash);
}

export interface CycleView {
  id: string;
  size: number;
  /** Members as `Name (file)` labels, in the server's order. */
  members: { key: string; label: string; file: string }[];
}

export function cycleViews(analysis: ModelAnalysis): CycleView[] {
  return analysis.cycles.map((component) => ({
    id: component.join('|'),
    size: component.length,
    members: component.map((key) => ({ key, label: entityLabel(key), file: keyFile(key) })),
  }));
}

export interface SelfCallView {
  key: string;
  label: string;
  file: string;
}

export function selfCallViews(analysis: ModelAnalysis): SelfCallView[] {
  return analysis.selfCalls.map((key) => ({ key, label: entityLabel(key), file: keyFile(key) }));
}

/** Shown wherever cycles or isolated entities are listed: edges are matched by name, not resolved. */
export const NAME_RESOLVED_NOTE =
  'Call edges come from line scanning and are matched by name: treat these as leads to check in the source.';

export interface AnalysisSummary {
  cycles: number;
  selfCalls: number;
  cyclicEntities: number;
  unused: number;
  unusedShown: number;
  entities: number;
  relations: number;
}

export function analysisSummary(analysis: ModelAnalysis): AnalysisSummary {
  return {
    cycles: analysis.cycles.length,
    selfCalls: analysis.selfCallCount,
    cyclicEntities: analysis.cyclicEntities,
    unused: analysis.unusedCount,
    unusedShown: analysis.unused.length,
    entities: analysis.entityCount,
    relations: analysis.relationCount,
  };
}

export function summaryLine(summary: AnalysisSummary): string {
  const cycles = summary.cycles === 1 ? '1 cycle' : `${summary.cycles} cycles`;
  return `${cycles} · ${summary.unused} isolated · ${summary.entities} entities · ${summary.relations} relations`;
}

export type DeltaTone = 'danger' | 'warn' | 'good' | 'muted' | 'accent';

export interface DeltaView {
  label: string;
  value: string;
  tone: DeltaTone;
  /** True for cycles/self-calls/isolated: an increase is a risk, not growth. */
  risk: boolean;
}

const DELTA_LABELS: { key: keyof AnalysisDelta; label: string; risk: boolean }[] = [
  { key: 'cycles', label: 'cycles', risk: true },
  { key: 'cyclicEntities', label: 'cyclic entities', risk: true },
  { key: 'selfCalls', label: 'self calls', risk: true },
  { key: 'isolated', label: 'isolated', risk: true },
  { key: 'entities', label: 'entities', risk: false },
  { key: 'relations', label: 'relations', risk: false },
];

/** Format the server-computed counters only: no graph or count is recomputed in the browser. */
export function deltaViews(delta: AnalysisDelta | null): DeltaView[] {
  if (!delta) return [];
  return DELTA_LABELS.map(({ key, label, risk }) => {
    const value = delta[key];
    const tone: DeltaTone =
      value === 0
        ? 'muted'
        : value > 0
          ? risk
            ? 'danger'
            : 'accent'
          : risk
            ? 'good'
            : 'warn';
    return {
      label,
      value: value > 0 ? `+${value}` : String(value),
      tone,
      risk,
    };
  });
}

/** Short, honest description of what the signed counters compare against. */
export function baselineLabel(baseline: AnalysisBaseline): string {
  if (baseline.source === 'review') return `vs ${baseline.ref ?? 'target'} (PR)`;
  if (baseline.source === 'head') return `vs ${baseline.ref ?? 'HEAD'}`;
  return 'no baseline';
}

/** The server already ranks rows; keep that order and only cut to what fits the panel. */
export function topDegrees(rows: DegreeRow[], limit: number): DegreeRow[] {
  return rows.slice(0, Math.max(0, limit));
}

export function unusedByFile(rows: UnusedRow[]): { file: string; rows: UnusedRow[] }[] {
  const groups = new Map<string, UnusedRow[]>();
  for (const row of rows) {
    const file = row.file ?? keyFile(row.key);
    groups.set(file, [...(groups.get(file) ?? []), row]);
  }
  return [...groups.entries()]
    .sort(([left], [right]) => left.localeCompare(right))
    .map(([file, grouped]) => ({ file, rows: grouped }));
}
