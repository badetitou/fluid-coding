import {
  PLUGIN_VIEW_LIMITS,
  pluginAnnotationsSchema,
  pluginFindingsSchema,
  pluginGroupsSchema,
  type PluginAnnotations,
  type PluginFindings,
  type PluginGroups,
} from '@fluid-coding/contracts';
import { capNote, clip, plural } from './model';

// Pure logic of the review shapes (ADR-0066): `groups`, `annotations`, `findings`. Each answer is
// validated by its zod schema (a broken shape is drawn as the JSON tree by the caller), cut at the
// documented limits, and described as plain rows. Labelling rules (ADR-0066 section 5): truncation is
// "N of M", absence is "none found" with the scope, approximate is a flag, a finding shows its state.

const L = PLUGIN_VIEW_LIMITS;

// ---------------------------------------------------------------- shared

export type Confidence = 'exact' | 'likely' | 'low';

/** "none found" with what was searched; never "none". */
export function noneFound(scope: string): string {
  return scope.trim() === '' ? 'none found' : `none found (${clip(scope, L.detailChars).text})`;
}

// ---------------------------------------------------------------- groups

export interface StatusLine {
  viewed: number;
  skimmed: number;
  changed: number;
  unviewed: number;
  total: number;
}

export interface ProgressLine {
  files: StatusLine;
  entities: StatusLine;
  /** "2 of 4 files viewed, 1 skimmed, 1 unviewed". */
  text: string;
}

export interface FileRow {
  path: string;
  entities: number;
  state: string | undefined;
}

export interface CellRow {
  id: string;
  label: string;
  summary: string;
  progress: ProgressLine | null;
  files: FileRow[];
  note: string | null;
}

export interface LayerRow {
  id: string;
  label: string;
  summary: string;
  progress: ProgressLine | null;
  cells: CellRow[];
  note: string | null;
}

export interface GroupsDisplay {
  kind: 'groups';
  /** Set when nothing changed: the "none found" line. */
  empty: string | null;
  scope: string;
  summary: string;
  progress: ProgressLine | null;
  layers: LayerRow[];
  notes: string[];
}

const summaryOf = (counts: { files: number; entities: number }) =>
  `${plural(counts.entities, 'entity', 'entities')} in ${plural(counts.files, 'file')}`;

function statusText(noun: string, line: StatusLine): string {
  const label = line.total !== 1 ? noun : noun === 'entities' ? 'entity' : noun.replace(/s$/, '');
  const parts = ([['viewed', line.viewed], ['skimmed', line.skimmed], ['changed since viewed', line.changed], ['unviewed', line.unviewed]] as const)
    .filter(([, value]) => value > 0)
    .map(([name, value]) => `${value.toLocaleString('en')} ${name}`);
  return `${line.total.toLocaleString('en')} ${label}: ${parts.length > 0 ? parts.join(', ') : 'none'}`;
}

function progressOf(progress: { files: StatusLine; entities: StatusLine } | undefined): ProgressLine | null {
  if (!progress) return null;
  const { files, entities } = progress;
  return { files, entities, text: `${statusText('files', files)}; ${statusText('entities', entities)}` };
}

/** Width in percent of each status segment of a bar; they sum to 100 unless the total is 0. */
export function segments(line: StatusLine): { status: 'viewed' | 'skimmed' | 'changed' | 'unviewed'; percent: number }[] {
  const order = ['viewed', 'skimmed', 'changed', 'unviewed'] as const;
  if (line.total === 0) return [];
  return order.map((status) => ({ status, percent: (line[status] / line.total) * 100 }));
}

function cellRow(cell: PluginGroups['layers'][number]['cells'][number]): CellRow {
  const files = cell.files.slice(0, L.groupFiles).map((file) => ({ path: file.path, entities: file.entities, state: file.state }));
  return {
    id: cell.id,
    label: clip(cell.label, L.labelChars).text,
    summary: summaryOf(cell.counts),
    progress: progressOf(cell.progress),
    files,
    note: capNote(files.length, cell.filesTotal, 'file'),
  };
}

export function describeGroups(groups: PluginGroups): GroupsDisplay {
  const notes: string[] = [];
  let cellBudget: number = L.groupCells;
  const layers = groups.layers.slice(0, L.groupLayers).map((layer): LayerRow => {
    const cells = layer.cells.slice(0, Math.max(0, cellBudget)).map(cellRow);
    cellBudget -= cells.length;
    return {
      id: layer.id,
      label: clip(layer.label, L.labelChars).text,
      summary: summaryOf(layer.counts),
      progress: progressOf(layer.progress),
      cells,
      note: capNote(cells.length, layer.cellsTotal, 'cell'),
    };
  });
  const layersNote = capNote(layers.length, groups.layersTotal, 'layer');
  if (layersNote) notes.push(layersNote);
  if (groups.deletedFiles && groups.deletedFiles.length > 0) {
    const total = groups.deletedTotal ?? groups.deletedFiles.length;
    const cut = groups.deletedFiles.length < total ? `${groups.deletedFiles.length.toLocaleString('en')} of ${total.toLocaleString('en')}` : `${total.toLocaleString('en')}`;
    notes.push(`Only deleted or trimmed, in no cell (${cut}): ${groups.deletedFiles.join(', ')}`);
  }
  if (groups.unplacedFiles) {
    notes.push(`${groups.unplacedFiles.toLocaleString('en')} changed files hold no placed entity and are in no cell.`);
  }
  const empty = groups.counts.entities === 0 && groups.counts.files === 0 ? noneFound(groups.scope) : null;
  return {
    kind: 'groups',
    empty,
    scope: groups.scope,
    summary: summaryOf(groups.counts),
    progress: progressOf(groups.progress),
    layers,
    notes,
  };
}

// ---------------------------------------------------------------- annotations

export interface AnnotationRow {
  id: string;
  path: string;
  /** `new 31` or `old 31-45`. */
  where: string;
  kind: 'chip' | 'fold';
  label: string;
  detail: string | undefined;
  confidence: Confidence;
  approximate: boolean;
  source: string;
  /** A fold the plugin is not certain of is drawn open. */
  open: boolean;
  foldReason: string | undefined;
}

export interface AnnotationsDisplay {
  kind: 'annotations';
  scope: string;
  empty: string | null;
  rows: AnnotationRow[];
  /** Cut by a limit, or by the plugin itself. */
  note: string | null;
}

type Anchored = PluginAnnotations['annotations'][number];

function whereOf(a: Anchored): string {
  return a.endLine !== undefined && a.endLine !== a.line ? `${a.side} ${a.line}-${a.endLine}` : `${a.side} ${a.line}`;
}

export function annotationRow(a: Anchored): AnnotationRow {
  return {
    id: a.id,
    path: a.path,
    where: whereOf(a),
    kind: a.kind,
    label: clip(a.label, L.labelChars).text,
    detail: a.detail === undefined ? undefined : clip(a.detail, L.detailChars).text,
    confidence: a.confidence,
    approximate: a.approximate,
    source: a.source,
    open: a.kind === 'fold' && a.confidence !== 'exact',
    foldReason: a.foldReason,
  };
}

/** At most `perFile` per path and `max` in all, in the order received; the rest is counted by the caller. */
function limitPerFile(list: Anchored[], perFile: number, max: number): Anchored[] {
  const seen = new Map<string, number>();
  const kept: Anchored[] = [];
  for (const a of list) {
    if (kept.length >= max) break;
    const n = seen.get(a.path) ?? 0;
    if (n >= perFile) continue;
    seen.set(a.path, n + 1);
    kept.push(a);
  }
  return kept;
}

export function describeAnnotations(answer: PluginAnnotations): AnnotationsDisplay {
  const kept = limitPerFile(answer.annotations, L.annotationsPerFile, L.annotations);
  return {
    kind: 'annotations',
    scope: answer.scope,
    empty: answer.total === 0 ? noneFound(answer.scope) : null,
    rows: kept.map(annotationRow),
    note: capNote(kept.length, answer.total, 'annotation'),
  };
}

// ---------------------------------------------------------------- findings

export interface FindingRow {
  id: string;
  path: string;
  where: string;
  label: string;
  detail: string | undefined;
  /** `verified`, `grounded` or `unverified`: always shown. */
  state: 'verified' | 'grounded' | 'unverified';
  rule: string;
  ruleSummary: string;
  approximate: boolean;
  confidence: Confidence;
  source: string;
  /** Findings that share this one's `repeatKey`, itself included. */
  repeats: number;
}

export interface RuleLine {
  rule: string;
  text: string;
}

export interface FindingsDisplay {
  kind: 'findings';
  scope: string;
  empty: string | null;
  rows: FindingRow[];
  rules: RuleLine[];
  note: string | null;
}

/** Collapses findings that share a `repeatKey`; the first of each keeps its place. */
export function collapseRepeats(list: PluginFindings['findings']): FindingRow[] {
  const byKey = new Map<string, FindingRow>();
  const perRule = new Map<string, number>();
  const rows: FindingRow[] = [];
  for (const f of list) {
    const key = `${f.rule}\u0000${f.repeatKey}`;
    const known = byKey.get(key);
    if (known) {
      known.repeats += 1;
      continue;
    }
    const taken = perRule.get(f.rule) ?? 0;
    if (taken >= L.findingsPerRule || rows.length >= L.findings) continue;
    perRule.set(f.rule, taken + 1);
    const row: FindingRow = {
      id: f.id,
      path: f.path,
      where: whereOf(f),
      label: clip(f.label, L.labelChars).text,
      detail: f.detail === undefined ? undefined : clip(f.detail, L.detailChars).text,
      state: f.state,
      rule: f.rule,
      ruleSummary: clip(f.ruleSummary, L.ruleSummaryChars).text,
      approximate: f.approximate,
      confidence: f.confidence,
      source: f.source,
      repeats: 1,
    };
    byKey.set(key, row);
    rows.push(row);
  }
  return rows;
}

export function describeFindings(answer: PluginFindings): FindingsDisplay {
  const rows = collapseRepeats(answer.findings);
  return {
    kind: 'findings',
    scope: answer.scope,
    empty: answer.total === 0 ? noneFound(answer.scope) : null,
    rows,
    rules: answer.rules.map((r) => ({ rule: r.rule, text: `${r.shown.toLocaleString('en')} of ${r.total.toLocaleString('en')}` })),
    note: capNote(answer.findings.length, answer.total, 'finding'),
  };
}

// ---------------------------------------------------------------- detection

export type ReviewDisplay = GroupsDisplay | AnnotationsDisplay | FindingsDisplay;

/** The review shape `data` is, when it is a valid one; `null` leaves it to the caller (JSON tree). */
export function describeReviewShape(data: unknown): ReviewDisplay | null {
  if (typeof data !== 'object' || data === null || Array.isArray(data)) return null;
  const view = (data as { view?: unknown }).view;
  if (view === 'groups') {
    const parsed = pluginGroupsSchema.safeParse(data);
    return parsed.success ? describeGroups(parsed.data) : null;
  }
  if (view === 'annotations') {
    const parsed = pluginAnnotationsSchema.safeParse(data);
    return parsed.success ? describeAnnotations(parsed.data) : null;
  }
  if (view === 'findings') {
    const parsed = pluginFindingsSchema.safeParse(data);
    return parsed.success ? describeFindings(parsed.data) : null;
  }
  return null;
}
