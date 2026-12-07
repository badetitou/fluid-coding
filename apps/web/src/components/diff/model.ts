import { PLUGIN_VIEW_LIMITS, type PluginAnnotations } from '@fluid-coding/contracts';
import type { DiffLine } from '../../mock/data';
import { clip } from '../../pages/pluginResult/model';

// Pure logic of the diff view (ADR-0066 `annotations`): which annotations belong to a file, which rows a
// diff shows once folds are collapsed, and which rows are in the window. A fold never hides a line that
// carries a chip or a changed-since-viewed marker.

export type Anno = PluginAnnotations['annotations'][number];

export interface FileNotes {
  chips: Anno[];
  folds: Anno[];
  /** `Showing 200 of 340 annotations`, or null when nothing was cut. */
  note: string | null;
  /** The answers named this file at all. */
  any: boolean;
  scope: string;
}

const L = PLUGIN_VIEW_LIMITS;
const n = (value: number) => value.toLocaleString('en');
const fit = (a: Anno): Anno => ({
  ...a,
  label: clip(a.label, L.labelChars).text,
  ...(a.detail === undefined ? {} : { detail: clip(a.detail, L.detailChars).text }),
});

/** The annotations of `path` from every answer: cut at the per-file limit, counted for "N of M". */
export function notesFor(path: string, answers: readonly PluginAnnotations[]): FileNotes {
  const mine: Anno[] = [];
  let shown = 0;
  let total = 0;
  for (const answer of answers) {
    for (const a of answer.annotations) if (a.path === path) mine.push(a);
    shown += answer.shown;
    total += answer.total;
  }
  const kept = mine.slice(0, L.annotationsPerFile).map(fit);
  const note =
    mine.length > kept.length
      ? `Showing ${n(kept.length)} of ${n(mine.length)} annotations for this file.`
      : total > shown
        ? `Showing ${n(shown)} of ${n(total)} annotations; the plugin cut the rest, so this file may have more.`
        : null;
  return {
    chips: kept.filter((a) => a.kind === 'chip'),
    folds: kept.filter((a) => a.kind === 'fold'),
    note,
    any: mine.length > 0,
    scope: answers.map((a) => a.scope).filter(Boolean).join('; '),
  };
}

export type DiffRow =
  | { kind: 'hunk'; key: string; text: string }
  | { kind: 'line'; key: string; line: DiffLine; chips: Anno[] }
  | { kind: 'fold'; key: string; note: Anno; hidden: number; open: boolean; locked: boolean }
  | { kind: 'detail'; key: string; note: Anno };

export interface RowOptions {
  /** Keys of folds the reviewer opened and ids of chips whose detail is open. */
  opened: ReadonlySet<string>;
  /** New-side line numbers with a changed-since-viewed marker. */
  markedNew?: ReadonlySet<number>;
  /** The whole file changed since it was viewed: nothing may be hidden. */
  protectAll?: boolean;
}

const numberOn = (line: DiffLine, side: Anno['side']) => (side === 'new' ? line.new : line.old);
const covers = (fold: Anno, line: DiffLine) => {
  const at = numberOn(line, fold.side);
  return at !== undefined && at >= fold.line && at <= (fold.endLine ?? fold.line);
};
const chipsOf = (line: DiffLine, chips: readonly Anno[]): Anno[] =>
  line.kind === 'hunk' ? [] : chips.filter((c) => numberOn(line, c.side) === c.line);

/** The collapsible fold (exact confidence) that hides `line`, or null when it must stay visible. */
function hiddenBy(line: DiffLine, notes: FileNotes, opts: RowOptions): Anno | null {
  if (line.kind === 'hunk' || opts.protectAll) return null;
  if (chipsOf(line, notes.chips).length > 0) return null;
  if (line.new !== undefined && opts.markedNew?.has(line.new)) return null;
  return notes.folds.find((f) => f.confidence === 'exact' && covers(f, line)) ?? null;
}

function pushLine(rows: DiffRow[], line: DiffLine, index: number, notes: FileNotes, opts: RowOptions): void {
  if (line.kind === 'hunk') {
    rows.push({ kind: 'hunk', key: `hunk:${index}`, text: line.text });
    return;
  }
  const chips = chipsOf(line, notes.chips);
  rows.push({ kind: 'line', key: `${line.kind}:${index}`, line, chips });
  for (const chip of chips) if (opts.opened.has(chip.id)) rows.push({ kind: 'detail', key: `detail:${chip.id}`, note: chip });
}

/** Rows of a diff: lines, collapsed runs, open-fold headers and chip details, in order. */
export function buildRows(lines: readonly DiffLine[], notes: FileNotes, opts: RowOptions): DiffRow[] {
  const rows: DiffRow[] = [];
  const announced = new Set<string>();
  let i = 0;
  while (i < lines.length) {
    const line = lines[i] as DiffLine;
    const fold = hiddenBy(line, notes, opts);
    if (fold) {
      let end = i;
      while (end + 1 < lines.length && hiddenBy(lines[end + 1] as DiffLine, notes, opts) === fold) end += 1;
      const key = `fold:${fold.id}:${i}`;
      const open = opts.opened.has(key);
      rows.push({ kind: 'fold', key, note: fold, hidden: end - i + 1, open, locked: false });
      if (open) for (let j = i; j <= end; j += 1) pushLine(rows, lines[j] as DiffLine, j, notes, opts);
      i = end + 1;
      continue;
    }
    // A fold the plugin is not certain of is drawn open, once, above its first line.
    for (const f of notes.folds) {
      if (f.confidence !== 'exact' && line.kind !== 'hunk' && covers(f, line) && !announced.has(f.id)) {
        announced.add(f.id);
        rows.push({ kind: 'fold', key: `fold:${f.id}:${i}`, note: f, hidden: 0, open: true, locked: true });
      }
    }
    pushLine(rows, line, i, notes, opts);
    i += 1;
  }
  return rows;
}

/** Indices of the rows a reviewer jumps between: chips and folds. */
export function noteRowIndices(rows: readonly DiffRow[]): number[] {
  const found: number[] = [];
  rows.forEach((row, index) => {
    if (row.kind === 'fold' || (row.kind === 'line' && row.chips.length > 0)) found.push(index);
  });
  return found;
}

/**
 * Chips whose anchor is not on a line of this diff (outside the changed hunks, or no such line on that
 * side): they cannot sit on a row, so the file header lists them instead.
 */
export function outsideChips(lines: readonly DiffLine[], chips: readonly Anno[]): Anno[] {
  const shown = { new: new Set<number>(), old: new Set<number>() };
  for (const line of lines) {
    if (line.kind === 'hunk') continue;
    if (line.new !== undefined) shown.new.add(line.new);
    if (line.old !== undefined) shown.old.add(line.old);
  }
  return chips.filter((chip) => !shown[chip.side].has(chip.line));
}

// ---------------------------------------------------------------- window

/** Top of each row (and the total at `[count]`); a row not measured yet counts as `estimate`. */
export function offsetsOf(keys: readonly string[], heights: ReadonlyMap<string, number>, estimate: number): Float64Array {
  const out = new Float64Array(keys.length + 1);
  for (let i = 0; i < keys.length; i += 1) out[i + 1] = (out[i] as number) + (heights.get(keys[i] as string) ?? estimate);
  return out;
}

/** Rows kept on each side of the view: more while the reviewer scrolls fast, so no frame is blank. */
export function overscanFor(pixelsPerEvent: number, rowHeight: number, base = 12, max = 160): number {
  return Math.min(max, base + Math.ceil(Math.abs(pixelsPerEvent) / Math.max(1, rowHeight)) * 4);
}

/** First and one-past-last row in view, with `overscan` rows on each side. */
export function windowOf(offsets: Float64Array, scrollTop: number, viewport: number, overscan: number): [number, number] {
  const count = offsets.length - 1;
  const search = (target: number) => {
    let lo = 0;
    let hi = count;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if ((offsets[mid + 1] as number) <= target) lo = mid + 1;
      else hi = mid;
    }
    return lo;
  };
  const top = Math.max(0, scrollTop);
  return [Math.max(0, search(top) - overscan), Math.min(count, search(top + viewport) + 1 + overscan)];
}

/** Where a link into the diff points (a finding's anchor); `nonce` changes with every request. */
export interface DiffFocus {
  path: string;
  line: number;
  side: 'new' | 'old';
  nonce: string;
}

/** Index of the code row that holds `line` on `side`, or -1 when the diff has no such line (outside its context). */
export function rowOfLine(rows: readonly DiffRow[], side: DiffFocus['side'], line: number): number {
  return rows.findIndex((row) => row.kind === 'line' && (side === 'new' ? row.line.new : row.line.old) === line);
}

/** The focus a URL asks for (`?file=&line=&side=`), or null when it names no file and line. */
export function focusFromSearch(search: URLSearchParams, nonce: string): DiffFocus | null {
  const path = search.get('file');
  const line = Number(search.get('line'));
  if (!path || !Number.isInteger(line) || line < 1) return null;
  return { path, line, side: search.get('side') === 'old' ? 'old' : 'new', nonce };
}
