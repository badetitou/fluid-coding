import {
  PLUGIN_VIEW_LIMITS,
  pluginMetricsSchema,
  pluginTableSchema,
  type PluginCell,
  type ReviewTabEntry,
} from '@fluid-coding/contracts';

// Pure logic of the `plugin-result` renderer (ADR-0064 R4i): which display shape a plugin's `data`
// has, and how much of it is drawn. The kernel never reads `data`; everything here is bounded so a
// plugin cannot make the page draw more than the limits of docs/contracts/process-plugins.md.

export const ROW_HEIGHT = 36;
export const COLUMN_MIN_WIDTH = 140;
/** Rows of a table shown before it scrolls. */
export const TABLE_VISIBLE_ROWS = 10;
const STRING_LIMIT = 300;
const CELL_LIMIT = 200;
const METRIC_LIMIT = 120;
const KEY_LIMIT = 200;
const TITLE_LIMIT = 1000;
/** Entries of one container looked at past the budget, to say "N+ more" without walking a huge one. */
const SCAN_SLACK = 1000;
const MESSAGE_LIMIT = 600;

const numberFormat = new Intl.NumberFormat('en', { maximumFractionDigits: 3 });

// ---------------------------------------------------------------- binding

export interface Target {
  analysis: string;
  result: string;
}

/** The analysis result a View reads, from its tab; `null` when the tab has no analysis binding. */
export function targetOf(tab: ReviewTabEntry): Target | null {
  const binding = tab.binding;
  return binding && 'analysis' in binding ? { analysis: binding.analysis, result: binding.result } : null;
}

/** The request path of a result: `/analysis/<id>/<result>`, each segment escaped. */
export function resultPath(target: Target): string {
  return `/analysis/${encodeURIComponent(target.analysis)}/${encodeURIComponent(target.result)}`;
}

// ---------------------------------------------------------------- text

/** Cuts `text` to `max` UTF-16 units without leaving half of a surrogate pair. */
export function clip(text: string, max: number): { text: string; clipped: boolean } {
  if (text.length <= max) return { text, clipped: false };
  const last = text.charCodeAt(max - 1);
  const end = last >= 0xd800 && last <= 0xdbff ? max - 1 : max;
  return { text: `${text.slice(0, end)}…`, clipped: true };
}

/** Grouped digits up to 1e15, exponent notation beyond (a grouped 1e308 would be 400 characters); `-0` is `0`. */
export function formatNumber(value: number): string {
  if (!Number.isFinite(value)) return String(value);
  if (value === 0) return '0';
  if (Math.abs(value) >= 1e15) return value.toExponential(3).replace(/\.?0+e/, 'e');
  return numberFormat.format(value);
}

/** The tooltip of a table cell: its text, cut at a bound so a huge string never fills the DOM. */
export function cellTitle(cell: PluginCell): string | undefined {
  return typeof cell === 'string' ? clip(cell, TITLE_LIMIT).text : undefined;
}

/** A table cell as text; `null` is a dash so an empty cell is visible. */
export function cellText(cell: PluginCell): string {
  if (cell === null) return '—';
  if (typeof cell === 'number') return formatNumber(cell);
  if (typeof cell === 'string') return clip(cell, CELL_LIMIT).text;
  return String(cell);
}

/** "1 row", "2 rows". */
export function plural(count: number, noun: string, many = `${noun}s`): string {
  return `${count.toLocaleString('en')} ${count === 1 ? noun : many}`;
}

/** What a capped list says about what it left out; `null` when nothing was. */
export function capNote(shown: number, total: number, noun: string): string | null {
  return total > shown
    ? `Showing the first ${shown.toLocaleString('en')} of ${plural(total, noun)}.`
    : null;
}

// ---------------------------------------------------------------- problems

export interface Problem {
  code: string;
  message: string;
}

/** The `{ code?, message }` a failed or unsupported answer carries in `data`, when it has a message. */
export function problemOf(data: unknown): Problem | undefined {
  if (typeof data !== 'object' || data === null || Array.isArray(data)) return undefined;
  const fields = data as Record<string, unknown>;
  const message = fields['message'];
  if (typeof message !== 'string' || message.trim() === '') return undefined;
  const code = fields['code'];
  return { code: typeof code === 'string' ? clip(code, 80).text : '', message: clip(message, MESSAGE_LIMIT).text };
}

/** `code: message`, or the message alone when the plugin sent no code. */
export function problemLine(problem: Problem | undefined, fallback: string): string {
  if (!problem) return fallback;
  return problem.code ? `${problem.code}: ${problem.message}` : problem.message;
}

// ---------------------------------------------------------------- the JSON tree

export type TreeKind = 'object' | 'array' | 'string' | 'number' | 'boolean' | 'null';

export interface TreeNode {
  /** The key, cut at 200 characters. */
  key: string;
  /** The key cut at a larger bound, only when `key` was cut: for a tooltip. */
  title: string | undefined;
  kind: TreeKind;
  /** A scalar's text, or a container's summary (`3 keys`, `5 items`). */
  text: string;
  /** A string that was cut. */
  clipped: boolean;
  children: TreeNode[];
  /** Children of a container that are not built: past the depth or the entry budget. */
  hidden: number;
  /** The container is larger than what was scanned: `hidden` and the summary read "at least". */
  approx: boolean;
}

interface Budget {
  left: number;
  depth: number;
}

function leaf(key: string, kind: TreeKind, text: string, clipped = false): TreeNode {
  const cut = clip(key, KEY_LIMIT);
  const title = cut.clipped ? clip(key, TITLE_LIMIT).text : undefined;
  return { key: cut.text, title, kind, text, clipped, children: [], hidden: 0, approx: false };
}

function scalar(key: string, value: unknown): TreeNode {
  if (typeof value === 'string') {
    const cut = clip(value, STRING_LIMIT);
    return leaf(key, 'string', JSON.stringify(cut.text), cut.clipped);
  }
  if (typeof value === 'number') return leaf(key, 'number', formatNumber(value));
  if (typeof value === 'boolean') return leaf(key, 'boolean', String(value));
  return leaf(key, 'null', 'null');
}

/**
 * At most `limit` entries of a container, without walking the rest of a huge one: an array is sliced,
 * an object is read with `for...in` and stopped. `total` is exact unless `more` is set.
 */
function take(value: object, limit: number): { entries: [string, unknown][]; total: number; more: boolean } {
  if (Array.isArray(value)) {
    const entries = value.slice(0, limit).map((item, index): [string, unknown] => [String(index), item]);
    return { entries, total: value.length, more: false };
  }
  const entries: [string, unknown][] = [];
  const source = value as Record<string, unknown>;
  for (const childKey in source) {
    if (entries.length >= limit) return { entries, total: entries.length, more: true };
    entries.push([childKey, source[childKey]]);
  }
  return { entries, total: entries.length, more: false };
}

function node(key: string, value: unknown, level: number, budget: Budget): TreeNode {
  budget.left -= 1;
  if (typeof value !== 'object' || value === null) return scalar(key, value);
  const isArray = Array.isArray(value);
  const atDepth = level >= budget.depth;
  const { entries, total, more } = take(value, Math.max(0, atDepth ? 0 : budget.left) + SCAN_SLACK);
  const count = `${total.toLocaleString('en')}${more ? '+' : ''}`;
  const noun = isArray ? 'item' : 'key';
  const container = leaf(key, isArray ? 'array' : 'object', `${count} ${count === '1' ? noun : `${noun}s`}`);
  container.approx = more;
  if (atDepth) {
    container.hidden = total;
    return container;
  }
  for (const [childKey, child] of entries) {
    if (budget.left <= 0) container.hidden += 1;
    else container.children.push(node(childKey, child, level + 1, budget));
  }
  container.hidden += total - entries.length;
  return container;
}

/** A bounded tree of any JSON value: at most `entries` nodes and `depth` levels; the rest is counted. */
export function buildTree(
  value: unknown,
  limits: { depth: number; entries: number } = { depth: PLUGIN_VIEW_LIMITS.treeDepth, entries: PLUGIN_VIEW_LIMITS.treeEntries },
): TreeNode {
  return node('data', value, 0, { left: limits.entries, depth: limits.depth });
}

/** Everything the tree left out, for the line under it. */
export function hiddenCount(tree: TreeNode): number {
  return tree.hidden + tree.children.reduce((sum, child) => sum + hiddenCount(child), 0);
}

/** Whether some container was larger than what was scanned, so `hiddenCount` is a lower bound. */
export function hiddenIsApprox(tree: TreeNode): boolean {
  return tree.approx || tree.children.some(hiddenIsApprox);
}

// ---------------------------------------------------------------- shape detection

export interface MetricItem {
  label: string;
  value: string;
  unit: string | undefined;
}

export type Display =
  | { kind: 'empty'; reason: string }
  | { kind: 'metrics'; items: MetricItem[]; total: number }
  | { kind: 'table'; columns: string[]; rows: PluginCell[][]; totalRows: number; totalColumns: number }
  | { kind: 'tree'; tree: TreeNode };

const NO_DATA: Display = { kind: 'empty', reason: 'The plugin answered ready with no data.' };

/** A container with nothing in it, read from the bounded tree so a huge object is walked once. */
function isEmptyTree(tree: TreeNode): boolean {
  return (tree.kind === 'object' || tree.kind === 'array') && tree.children.length === 0 && tree.hidden === 0;
}

/** Why a table is empty: "none found" with the scope the plugin gave, never a bare absence. */
function emptyTableReason(data: unknown): string {
  const scope = (data as { scope?: unknown }).scope;
  return typeof scope === 'string' && scope.trim() !== ''
    ? `No rows: none found (${clip(scope, MESSAGE_LIMIT).text}).`
    : 'The plugin returned a table with no rows and gave no scope.';
}

/** The `total` a plugin sent beside a cut list (ADR-0066), when it is a sane count; else the rows held. */
function declaredTotal(data: unknown, held: number): number {
  const total = (data as { total?: unknown }).total;
  return typeof total === 'number' && Number.isInteger(total) && total >= held ? total : held;
}

/**
 * Which shape `data` is drawn as: a valid `metrics` or `table` as such, nothing at all as empty, and
 * anything else (an unknown `view`, a malformed shape, free data) as a JSON tree. The result holds at
 * most the documented limits; the totals say what was left out.
 */
export function describeData(data: unknown): Display {
  if (data === null || data === undefined) return NO_DATA;
  // One property read decides whether a schema is worth running: free data never pays for zod.
  const view = typeof data === 'object' && !Array.isArray(data) ? (data as { view?: unknown }).view : undefined;
  const metrics = view === 'metrics' ? pluginMetricsSchema.safeParse(data) : { success: false as const };
  if (metrics.success) {
    const { items } = metrics.data;
    if (items.length === 0) return { kind: 'empty', reason: 'The plugin reported no metrics.' };
    const shown = items.slice(0, PLUGIN_VIEW_LIMITS.metricItems).map((item) => ({
      label: clip(item.label, METRIC_LIMIT).text,
      value: typeof item.value === 'number' ? formatNumber(item.value) : clip(item.value, METRIC_LIMIT).text,
      unit: item.unit === undefined ? undefined : clip(item.unit, 20).text,
    }));
    return { kind: 'metrics', items: shown, total: items.length };
  }
  const table = view === 'table' ? pluginTableSchema.safeParse(data) : { success: false as const };
  if (table.success) {
    const { columns, rows } = table.data;
    if (rows.length === 0) return { kind: 'empty', reason: emptyTableReason(data) };
    const width = Math.min(columns.length, PLUGIN_VIEW_LIMITS.tableColumns);
    return {
      kind: 'table',
      columns: columns.slice(0, width).map((column) => clip(column, CELL_LIMIT).text),
      rows: rows.slice(0, PLUGIN_VIEW_LIMITS.tableRows).map((row) => (width < row.length ? row.slice(0, width) : row)),
      totalRows: declaredTotal(data, rows.length),
      totalColumns: columns.length,
    };
  }
  const tree = buildTree(data);
  return isEmptyTree(tree) ? NO_DATA : { kind: 'tree', tree };
}

// ---------------------------------------------------------------- review tabs (#311)

/** Built-in results that are never `annotations`: the diff view does not ask for them. */
const NOT_ANNOTATIONS: ReadonlySet<string> = new Set(['change-shape.groups', 'linked-tests.report']);

/**
 * The results the diff view reads annotations from: the bound `plugin-result` tabs of the review bar,
 * minus the built-in ones known to answer another shape (asking would run an analysis for nothing).
 */
export function annotationTargets(tabs: readonly ReviewTabEntry[]): Target[] {
  return tabs.flatMap((tab) => {
    const target = tab.bound && tab.renderer === 'plugin-result' ? targetOf(tab) : null;
    return target && !NOT_ANNOTATIONS.has(`${target.analysis}.${target.result}`) ? [target] : [];
  });
}

/** "Linked tests found for 9 of 14 changed entities", from the counts of a `linked-tests.report`; else `null`. */
export function linkedSummary(data: unknown): string | null {
  if (typeof data !== 'object' || data === null) return null;
  const { linkedFound, total } = data as { linkedFound?: unknown; total?: unknown };
  if (!Number.isInteger(linkedFound) || !Number.isInteger(total)) return null;
  const found = linkedFound as number;
  const all = total as number;
  if (found < 0 || found > all) return null;
  return `Linked tests found for ${found.toLocaleString('en')} of ${plural(all, 'changed entity', 'changed entities')}; the others are none linked: unknown, not untested.`;
}
