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

export function formatNumber(value: number): string {
  return Number.isFinite(value) ? numberFormat.format(value) : String(value);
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
  key: string;
  kind: TreeKind;
  /** A scalar's text, or a container's summary (`3 keys`, `5 items`). */
  text: string;
  /** A string that was cut. */
  clipped: boolean;
  children: TreeNode[];
  /** Children of a container that are not built: past the depth or the entry budget. */
  hidden: number;
}

interface Budget {
  left: number;
  depth: number;
}

function scalar(key: string, value: unknown): TreeNode {
  if (typeof value === 'string') {
    const cut = clip(value, STRING_LIMIT);
    return { key, kind: 'string', text: JSON.stringify(cut.text), clipped: cut.clipped, children: [], hidden: 0 };
  }
  if (typeof value === 'number') return { key, kind: 'number', text: formatNumber(value), clipped: false, children: [], hidden: 0 };
  if (typeof value === 'boolean') return { key, kind: 'boolean', text: String(value), clipped: false, children: [], hidden: 0 };
  return { key, kind: 'null', text: 'null', clipped: false, children: [], hidden: 0 };
}

function node(key: string, value: unknown, level: number, budget: Budget): TreeNode {
  budget.left -= 1;
  if (typeof value !== 'object' || value === null) return scalar(key, value);
  const isArray = Array.isArray(value);
  const entries: [string, unknown][] = isArray
    ? (value as unknown[]).map((item, index) => [String(index), item])
    : Object.entries(value);
  const text = isArray ? plural(entries.length, 'item') : plural(entries.length, 'key');
  const container: TreeNode = { key, kind: isArray ? 'array' : 'object', text, clipped: false, children: [], hidden: 0 };
  if (level >= budget.depth) {
    container.hidden = entries.length;
    return container;
  }
  for (const [childKey, child] of entries) {
    if (budget.left <= 0) {
      container.hidden += 1;
    } else {
      container.children.push(node(childKey, child, level + 1, budget));
    }
  }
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

function isEmptyData(data: unknown): boolean {
  if (data === null || data === undefined) return true;
  if (Array.isArray(data)) return data.length === 0;
  return typeof data === 'object' && Object.keys(data).length === 0;
}

/**
 * Which shape `data` is drawn as: a valid `metrics` or `table` as such, nothing at all as empty, and
 * anything else (an unknown `view`, a malformed shape, free data) as a JSON tree. The result holds at
 * most the documented limits; the totals say what was left out.
 */
export function describeData(data: unknown): Display {
  if (isEmptyData(data)) return { kind: 'empty', reason: 'The plugin answered ready with no data.' };
  const metrics = pluginMetricsSchema.safeParse(data);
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
  const table = pluginTableSchema.safeParse(data);
  if (table.success) {
    const { columns, rows } = table.data;
    if (rows.length === 0) return { kind: 'empty', reason: 'The plugin returned a table with no rows.' };
    const width = Math.min(columns.length, PLUGIN_VIEW_LIMITS.tableColumns);
    return {
      kind: 'table',
      columns: columns.slice(0, width).map((column) => clip(column, CELL_LIMIT).text),
      rows: rows.slice(0, PLUGIN_VIEW_LIMITS.tableRows).map((row) => (width < row.length ? row.slice(0, width) : row)),
      totalRows: rows.length,
      totalColumns: columns.length,
    };
  }
  return { kind: 'tree', tree: buildTree(data) };
}
