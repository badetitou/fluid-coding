import type {
  StructureImpactResponse,
  StructureMatrixResponse,
} from '@fluid-coding/contracts';

// Pure view logic for the Structure tabs (ADR-0063). The server decides what is a cell, a layer and an
// edge; this file only groups, filters and joins what the contract already gives, for display.

export type Matrix = NonNullable<StructureMatrixResponse['matrix']>;
export type Cell = Matrix['cells'][number];
export type Impact = NonNullable<StructureImpactResponse['impact']>;

export const COLUMN_WIDTH = 104;
export const ROW_HEIGHT = 60;
export const LABEL_WIDTH = 116;
export const HEADER_HEIGHT = 68;

// ---------------------------------------------------------------- grouping and filtering

/** `routes.agents` and `routes/agents` both belong to the `routes` group; a bare name is its own group. */
export function domainGroup(domain: string): string {
  const cut = domain.search(/[./]/);
  const head = cut > 0 ? domain.slice(0, cut) : domain;
  return head === '' ? '(root)' : head;
}

/** Entity keys read `model <language> . . <path>/<symbol>`; the language is the second token. */
export function memberLanguage(key: string): string {
  return key.split(' ')[1] ?? 'unknown';
}

export interface Filters {
  text: string;
  language: string | null;
}

export interface ColumnCell {
  /** The matrix cell id, or `group:<name>:<layer>` for a collapsed group. */
  id: string;
  layer: string;
  size: number;
  /** Matrix cell ids behind this slot: one for a domain column, many for a collapsed group. */
  cellIds: string[];
}

export interface Column {
  key: string;
  kind: 'domain' | 'group';
  label: string;
  group: string;
  /** How many domains the column stands for (1 for a domain column). */
  domainCount: number;
  /** Set on the first column of an expanded group: the header shows the collapse control. */
  groupStart: boolean;
  /** Whether this column belongs to a group that can be collapsed or expanded. */
  collapsible: boolean;
  cells: Record<string, ColumnCell>;
}

export interface GridModel {
  rows: Matrix['layers'];
  columns: Column[];
  /** Cells that survive the filters and sit on a listed layer: the cells the grid can draw. */
  visibleCells: number;
  /** Cells that passed the filters but sit on a layer the matrix does not list, so they are not drawn. */
  dropped: number;
  groups: string[];
}

interface Slot {
  cell: Cell;
  size: number;
}

/** Cells that pass the text and language filters; the size counts only members of the chosen language. */
export function filterCells(cells: Cell[], filters: Filters): Slot[] {
  const text = filters.text.trim().toLowerCase();
  const slots: Slot[] = [];
  for (const cell of cells) {
    if (text && !cell.domain.toLowerCase().includes(text)) continue;
    if (filters.language === null) {
      slots.push({ cell, size: cell.size });
      continue;
    }
    const size = cell.members.filter((key) => memberLanguage(key) === filters.language).length;
    if (size > 0) slots.push({ cell, size });
  }
  return slots;
}

/** Layers as rows, domains as columns, grouped by path prefix; collapsed groups are one summed column. */
export function buildGrid(matrix: Matrix, filters: Filters, expanded: ReadonlySet<string>): GridModel {
  // A cell on a layer the matrix does not list has no row to sit in: drop it everywhere and count it.
  const known = new Set(matrix.layers.map((layer) => layer.id));
  const filtered = filterCells(matrix.cells, filters);
  const slots = filtered.filter((slot) => known.has(slot.cell.layer));
  const dropped = filtered.length - slots.length;
  const rank = new Map(matrix.domains.map((domain, index) => [domain, index]));
  const byDomain = new Map<string, Slot[]>();
  for (const slot of slots) {
    const list = byDomain.get(slot.cell.domain);
    if (list) list.push(slot);
    else byDomain.set(slot.cell.domain, [slot]);
  }
  const domains = [...byDomain.keys()].sort(
    (a, b) => (rank.get(a) ?? Infinity) - (rank.get(b) ?? Infinity) || a.localeCompare(b),
  );
  const byGroup = new Map<string, string[]>();
  for (const domain of domains) {
    const group = domainGroup(domain);
    const list = byGroup.get(group);
    if (list) list.push(domain);
    else byGroup.set(group, [domain]);
  }
  const columns: Column[] = [];
  for (const [group, members] of byGroup) {
    const collapsible = members.length > 1;
    if (collapsible && !expanded.has(group)) {
      columns.push(groupColumn(group, members, byDomain));
      continue;
    }
    members.forEach((domain, index) =>
      columns.push(domainColumn(domain, group, byDomain.get(domain) ?? [], collapsible && index === 0, collapsible)),
    );
  }
  const used = new Set(slots.map((slot) => slot.cell.layer));
  const rows = [...matrix.layers].filter((layer) => used.has(layer.id)).sort((a, b) => a.order - b.order);
  return { rows, columns, visibleCells: slots.length, dropped, groups: [...byGroup].filter(([, d]) => d.length > 1).map(([g]) => g) };
}

function domainColumn(domain: string, group: string, slots: Slot[], groupStart: boolean, collapsible: boolean): Column {
  const cells: Record<string, ColumnCell> = {};
  for (const { cell, size } of slots) {
    cells[cell.layer] = { id: cell.id, layer: cell.layer, size, cellIds: [cell.id] };
  }
  return { key: `domain:${domain}`, kind: 'domain', label: domain, group, domainCount: 1, groupStart, collapsible, cells };
}

function groupColumn(group: string, members: string[], byDomain: Map<string, Slot[]>): Column {
  const cells: Record<string, ColumnCell> = {};
  for (const domain of members) {
    for (const { cell, size } of byDomain.get(domain) ?? []) {
      const existing = cells[cell.layer];
      if (existing) {
        existing.size += size;
        existing.cellIds.push(cell.id);
      } else {
        cells[cell.layer] = { id: `group:${group}:${cell.layer}`, layer: cell.layer, size, cellIds: [cell.id] };
      }
    }
  }
  return { key: `group:${group}`, kind: 'group', label: group, group, domainCount: members.length, groupStart: false, collapsible: true, cells };
}

// ---------------------------------------------------------------- windowing

/** Columns to render for a horizontal scroll position, plus an overscan on both sides. */
export function visibleRange(scrollLeft: number, viewport: number, count: number, overscan = 2): [number, number] {
  const first = Math.floor(Math.max(0, scrollLeft) / COLUMN_WIDTH) - overscan;
  const last = Math.ceil((Math.max(0, scrollLeft) + viewport) / COLUMN_WIDTH) + overscan;
  return [Math.max(0, first), Math.min(count, Math.max(0, last))];
}

/** The scroll offset that brings column `index` fully into view, or the current one when it already is. */
export function scrollToColumn(index: number, scrollLeft: number, viewport: number): number {
  const left = index * COLUMN_WIDTH;
  const visibleWidth = Math.max(0, viewport - LABEL_WIDTH);
  if (left < scrollLeft) return left;
  if (left + COLUMN_WIDTH > scrollLeft + visibleWidth) return left + COLUMN_WIDTH - visibleWidth;
  return scrollLeft;
}

/** The first and last rows of items of a vertical list shown in `viewport` pixels. */
export function listWindow(scrollTop: number, viewport: number, count: number, rowHeight: number, overscan = 4): [number, number] {
  const first = Math.floor(Math.max(0, scrollTop) / rowHeight) - overscan;
  const last = Math.ceil((Math.max(0, scrollTop) + viewport) / rowHeight) + overscan;
  return [Math.max(0, first), Math.min(count, Math.max(0, last))];
}

// ---------------------------------------------------------------- keyboard

export type Direction = 'left' | 'right' | 'up' | 'down' | 'home' | 'end';
export interface Position {
  column: number;
  row: number;
}

/** The nearest slot in a direction. Left and right stay in the row; up and down take the closest column. */
export function moveFocus(grid: GridModel, from: Position, direction: Direction): Position {
  const has = (column: number, row: number) => {
    const layer = grid.rows[row]?.id;
    return layer !== undefined && grid.columns[column]?.cells[layer] !== undefined;
  };
  const count = grid.columns.length;
  if (direction === 'left' || direction === 'right') {
    const step = direction === 'left' ? -1 : 1;
    for (let column = from.column + step; column >= 0 && column < count; column += step) {
      if (has(column, from.row)) return { column, row: from.row };
    }
    return from;
  }
  if (direction === 'home' || direction === 'end') {
    const range = [...Array(count).keys()];
    const found = (direction === 'home' ? range : range.reverse()).find((column) => has(column, from.row));
    return found === undefined ? from : { column: found, row: from.row };
  }
  const step = direction === 'up' ? -1 : 1;
  for (let row = from.row + step; row >= 0 && row < grid.rows.length; row += step) {
    let best: number | null = null;
    for (let column = 0; column < count; column += 1) {
      if (has(column, row) && (best === null || Math.abs(column - from.column) < Math.abs(best - from.column))) best = column;
    }
    if (best !== null) return { column: best, row };
  }
  return from;
}

/** The first slot of the grid in reading order (rows top to bottom), for the initial focus. */
export function firstPosition(grid: GridModel): Position | null {
  for (let row = 0; row < grid.rows.length; row += 1) {
    const layer = grid.rows[row]?.id ?? '';
    const column = grid.columns.findIndex((candidate) => candidate.cells[layer] !== undefined);
    if (column >= 0) return { column, row };
  }
  return null;
}

/** Where a matrix cell sits in the grid now (inside its collapsed group when the group is folded). */
export function locate(grid: GridModel, cellId: string): Position | null {
  for (let column = 0; column < grid.columns.length; column += 1) {
    const slots = grid.columns[column]?.cells ?? {};
    for (const [layer, slot] of Object.entries(slots)) {
      const row = grid.rows.findIndex((candidate) => candidate.id === layer);
      if (row >= 0 && slot.cellIds.includes(cellId)) return { column, row };
    }
  }
  return null;
}

/** The keyboard cursor by identity, so it survives folds and filters that renumber the columns. */
export interface Cursor {
  /** Column key (`domain:<name>` or `group:<name>`). */
  key: string;
  /** The group the column belongs to; the way back after a fold or unfold. */
  group: string;
  layer: string;
}

export function cursorOf(grid: GridModel, position: Position | null): Cursor | null {
  const column = position ? grid.columns[position.column] : undefined;
  const layer = position ? grid.rows[position.row]?.id : undefined;
  return column && layer !== undefined && column.cells[layer] ? { key: column.key, group: column.group, layer } : null;
}

/**
 * Where the cursor is in this grid. The same column when it still exists; otherwise its group: a folded
 * domain lands on the group column, an unfolded group on its first domain in the row, or on the first
 * cell of the group when that row is empty. Null when nothing of it is left.
 */
export function resolveCursor(grid: GridModel, cursor: Cursor | null): Position | null {
  if (!cursor) return null;
  const row = grid.rows.findIndex((candidate) => candidate.id === cursor.layer);
  if (row < 0) return null;
  const exact = grid.columns.findIndex((column) => column.key === cursor.key && column.cells[cursor.layer] !== undefined);
  if (exact >= 0) return { column: exact, row };
  const inGroup = grid.columns.flatMap((column, index) => (column.group === cursor.group ? [index] : []));
  const sameRow = inGroup.find((index) => grid.columns[index]?.cells[cursor.layer] !== undefined);
  if (sameRow !== undefined) return { column: sameRow, row };
  for (const index of inGroup) {
    const nearest = grid.rows.findIndex((candidate) => grid.columns[index]?.cells[candidate.id] !== undefined);
    if (nearest >= 0) return { column: index, row: nearest };
  }
  return null;
}

export type KeyAction = Direction | 'activate' | 'fold';
const KEY_DIRECTIONS: Record<string, Direction> = {
  ArrowLeft: 'left',
  ArrowRight: 'right',
  ArrowUp: 'up',
  ArrowDown: 'down',
  Home: 'home',
  End: 'end',
};

/** What a key does in the matrix. `g` folds only when pressed alone: Ctrl, Cmd and Alt belong to the browser. */
export function keyAction(key: string, modifiers: { ctrl: boolean; meta: boolean; alt: boolean }): KeyAction | null {
  const direction = KEY_DIRECTIONS[key];
  if (direction) return direction;
  if (key === 'Enter' || key === ' ') return 'activate';
  if (key.toLowerCase() === 'g' && !modifiers.ctrl && !modifiers.meta && !modifiers.alt) return 'fold';
  return null;
}

/** Escape in a text field edits that field (clear, then leave it); anywhere else it closes the inspector. */
export function escapeAction(tag: string, text: string): 'clear' | 'blur' | 'close' {
  if (tag === 'INPUT' || tag === 'SELECT' || tag === 'TEXTAREA') return text === '' ? 'blur' : 'clear';
  return 'close';
}

// ---------------------------------------------------------------- impact

export type ImpactMark = { status: 'changed' | 'impacted'; distance: number };

/** The impact of a working tree by cell id: a changed cell wins over an impacted one. */
export function joinImpact(impact: Impact | null): Map<string, ImpactMark> {
  const marks = new Map<string, ImpactMark>();
  if (!impact) return marks;
  for (const { id, distance } of impact.impactedCells) marks.set(id, { status: 'impacted', distance });
  for (const id of impact.changedCells) marks.set(id, { status: 'changed', distance: 0 });
  return marks;
}

/** One mark for a slot that may stand for several cells: changed beats impacted, nearer beats farther. */
export function slotImpact(cellIds: string[], marks: Map<string, ImpactMark>): ImpactMark | null {
  let best: ImpactMark | null = null;
  for (const id of cellIds) {
    const mark = marks.get(id);
    if (!mark) continue;
    if (!best || mark.distance < best.distance) best = mark;
  }
  return best;
}

/** Short text for a mark, so colour is never the only signal. */
export function impactLabel(mark: ImpactMark): string {
  return mark.status === 'changed' ? 'changed' : `impacted, ${mark.distance} ${mark.distance === 1 ? 'hop' : 'hops'}`;
}

// ---------------------------------------------------------------- edges and headers

export interface CellLink {
  cellId: string;
  kind: string;
  weight: number;
}

/** Incoming and outgoing typed edges of one cell, heaviest first. */
export function cellLinks(matrix: Matrix, cellId: string): { outgoing: CellLink[]; incoming: CellLink[] } {
  const index = matrix.cells.findIndex((cell) => cell.id === cellId);
  const outgoing: CellLink[] = [];
  const incoming: CellLink[] = [];
  if (index < 0) return { outgoing, incoming };
  for (const edge of matrix.kindEdges) {
    const from = matrix.cells[edge.from];
    const to = matrix.cells[edge.to];
    if (!from || !to) continue;
    if (edge.from === index) outgoing.push({ cellId: to.id, kind: edge.kind, weight: edge.weight });
    if (edge.to === index) incoming.push({ cellId: from.id, kind: edge.kind, weight: edge.weight });
  }
  const byWeight = (a: CellLink, b: CellLink) => b.weight - a.weight || a.cellId.localeCompare(b.cellId);
  return { outgoing: outgoing.sort(byWeight), incoming: incoming.sort(byWeight) };
}

/** `generic` languages use containers as units: say it plainly next to the skipped count. */
export function languageSummary(report: Matrix['languages'][number]): string {
  const skipped = report.skipped > 0 ? `, ${report.skipped} skipped` : '';
  return `${report.language} (${report.tier}${skipped})`;
}

/** Milliseconds to wait before asking again while the Model builds: 1 s, 2, 4, 8, then 10 s. */
export function backoffDelay(attempt: number): number {
  return Math.min(10_000, 1_000 * 2 ** Math.max(0, attempt));
}

// ---------------------------------------------------------------- labels and heat

/** Domain name without its group prefix, so a column under `routes` reads `agents`, not `routes.agents`. */
export function shortLabel(domain: string, group: string): string {
  if (domain === group || !domain.startsWith(group)) return domain;
  const rest = domain.slice(group.length).replace(/^[./]+/, '');
  return rest === '' ? domain : rest;
}

/** `file › symbol` from an entity key (`model rust . . crates/x/src/`a.rs`/Symbol#`); the key is the fallback. */
export function memberLabel(key: string): string {
  const path = key.split(' . . ')[1] ?? key;
  const parts = path.split('/');
  const symbol = parts[parts.length - 1] ?? path;
  const file = parts.length > 1 ? parts[parts.length - 2]?.replaceAll('`', '') : undefined;
  return file ? `${file} › ${symbol}` : symbol;
}

/** The largest cell of the grid, for the heat scale. */
export function maxSize(grid: GridModel): number {
  let max = 1;
  for (const column of grid.columns) for (const slot of Object.values(column.cells)) max = Math.max(max, slot.size);
  return max;
}

/** 0 to 1, square-root scaled so a few huge cells do not wash out the small ones. */
export function heat(size: number, max: number): number {
  return Math.round(Math.sqrt(Math.min(1, size / Math.max(1, max))) * 100) / 100;
}

/** One line for the header: what the working tree changed and what that reaches. */
export function impactSummary(impact: Impact | null): string {
  if (!impact) return 'Impact overlay unavailable';
  if (impact.changedFiles === 0) return `No working-tree changes against ${impact.base}`;
  const placed = impact.changedCells.length;
  return `${impact.changedFiles} changed ${impact.changedFiles === 1 ? 'file' : 'files'} in ${placed} ${placed === 1 ? 'cell' : 'cells'}, reaching ${impact.impactedCells.length} more (base ${impact.base})`;
}
