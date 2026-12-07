import { describe, expect, it } from 'vitest';
import {
  COLUMN_WIDTH,
  LABEL_WIDTH,
  backoffDelay,
  buildGrid,
  cellLinks,
  cursorOf,
  domainGroup,
  escapeAction,
  keyAction,
  resolveCursor,
  filterCells,
  firstPosition,
  heat,
  impactSummary,
  joinImpact,
  listWindow,
  locate,
  memberLabel,
  memberLanguage,
  moveFocus,
  scrollToColumn,
  shortLabel,
  slotImpact,
  visibleRange,
  type Cell,
  type Impact,
  type Matrix,
} from './model';

function cell(layer: string, domain: string, members: string[]): Cell {
  return { id: `${layer}:${domain}`, layer, domain, size: members.length, members };
}
const rust = (name: string) => `model rust . . crates/x/src/\`${name}.rs\`/${name}#`;
const ts = (name: string) => `model typescript . . src/\`${name}.ts\`/${name}#`;

const matrix: Matrix = {
  languages: [
    { language: 'rust', tier: 'dedicated', skipped: 0 },
    { language: 'typescript', tier: 'dedicated', skipped: 0 },
  ],
  layers: [
    { id: 'web', label: 'web', order: 1 },
    { id: 'domain', label: 'domain', order: 2 },
    { id: 'test', label: 'test', order: 3 },
  ],
  domains: ['routes.agents', 'routes.tasks', 'routes.chat', 'core', 'contracts/src'],
  cells: [
    cell('web', 'routes.agents', [rust('a'), rust('b'), ts('c')]),
    cell('web', 'routes.tasks', [rust('d')]),
    cell('domain', 'routes.agents', [rust('e')]),
    cell('domain', 'core', [rust('f'), rust('g')]),
    cell('domain', 'contracts/src', [ts('h')]),
  ],
  edges: [],
  kindEdges: [
    { from: 0, to: 3, kind: 'uses', weight: 2 },
    { from: 3, to: 0, kind: 'calls', weight: 5 },
    { from: 1, to: 0, kind: 'uses', weight: 1 },
  ],
  placed: 8,
};
const none = { text: '', language: null };

describe('grouping', () => {
  it('groups domain paths by their first segment', () => {
    expect(domainGroup('routes.agents')).toBe('routes');
    expect(domainGroup('contracts/src')).toBe('contracts');
    expect(domainGroup('core')).toBe('core');
    expect(domainGroup('')).toBe('(root)');
    expect(domainGroup('.hidden')).toBe('.hidden');
  });

  it('strips the group prefix for column labels and keeps odd names whole', () => {
    expect(shortLabel('routes.agents', 'routes')).toBe('agents');
    expect(shortLabel('routes', 'routes')).toBe('routes');
    expect(shortLabel('contracts/src', 'contracts')).toBe('src');
    expect(shortLabel('other', 'routes')).toBe('other');
  });

  it('reads the language and a readable label from an entity key', () => {
    expect(memberLanguage(rust('a'))).toBe('rust');
    expect(memberLanguage('weird')).toBe('unknown');
    expect(memberLabel(rust('a'))).toBe('a.rs › a#');
    expect(memberLabel('no-structure')).toBe('no-structure');
  });
});

describe('buildGrid', () => {
  it('collapses multi-domain groups into one summed column and keeps single domains', () => {
    const grid = buildGrid(matrix, none, new Set());
    expect(grid.columns.map((column) => column.key)).toEqual(['group:routes', 'domain:core', 'domain:contracts/src']);
    const routes = grid.columns[0];
    expect(routes?.kind).toBe('group');
    expect(routes?.domainCount).toBe(2);
    expect(routes?.cells['web']?.size).toBe(4);
    expect(routes?.cells['web']?.cellIds).toEqual(['web:routes.agents', 'web:routes.tasks']);
    expect(grid.groups).toEqual(['routes']);
  });

  it('expands a group into its domain columns in matrix order', () => {
    const grid = buildGrid(matrix, none, new Set(['routes']));
    expect(grid.columns.map((column) => column.label)).toEqual(['routes.agents', 'routes.tasks', 'core', 'contracts/src']);
    expect(grid.columns[0]?.groupStart).toBe(true);
    expect(grid.columns[1]?.groupStart).toBe(false);
    expect(grid.columns[2]?.collapsible).toBe(false);
  });

  it('orders rows by layer order and drops layers without a visible cell', () => {
    expect(buildGrid(matrix, none, new Set()).rows.map((row) => row.id)).toEqual(['web', 'domain']);
  });

  it('filters by domain text, case-insensitively', () => {
    const grid = buildGrid(matrix, { text: ' TASKS', language: null }, new Set());
    expect(grid.visibleCells).toBe(1);
    expect(grid.columns.map((column) => column.label)).toEqual(['routes.tasks']);
  });

  it('filters by language and counts only members of that language', () => {
    const slots = filterCells(matrix.cells, { text: '', language: 'typescript' });
    expect(slots.map((slot) => [slot.cell.id, slot.size])).toEqual([
      ['web:routes.agents', 1],
      ['domain:contracts/src', 1],
    ]);
  });

  it('is empty for an empty matrix and for a filter that matches nothing', () => {
    expect(buildGrid({ ...matrix, cells: [], domains: [] }, none, new Set()).columns).toEqual([]);
    expect(buildGrid(matrix, { text: 'zzz', language: null }, new Set()).columns).toEqual([]);
  });

  it('survives hundreds of domains', () => {
    const domains = Array.from({ length: 331 }, (_, index) => `grp${index % 40}.dom${index}`);
    const big: Matrix = { ...matrix, domains, cells: domains.map((domain) => cell('web', domain, [rust('x')])) };
    expect(buildGrid(big, none, new Set()).columns).toHaveLength(40);
    expect(buildGrid(big, none, new Set(big.domains.map(domainGroup))).columns).toHaveLength(331);
  });
});

describe('windowing', () => {
  it('renders only the visible columns plus overscan', () => {
    expect(visibleRange(0, 520, 331)).toEqual([0, 7]);
    expect(visibleRange(COLUMN_WIDTH * 100, 520, 331)).toEqual([98, 107]);
    expect(visibleRange(0, 520, 3)).toEqual([0, 3]);
    expect(visibleRange(-50, 520, 0)).toEqual([0, 0]);
  });

  it('scrolls only as far as needed to show a column', () => {
    const viewport = 600;
    expect(scrollToColumn(2, 0, viewport)).toBe(0);
    expect(scrollToColumn(2, 400, viewport)).toBe(2 * COLUMN_WIDTH);
    expect(scrollToColumn(10, 0, viewport)).toBe(11 * COLUMN_WIDTH - (viewport - LABEL_WIDTH));
  });

  it('windows a vertical list', () => {
    expect(listWindow(0, 100, 1000, 20)).toEqual([0, 9]);
    expect(listWindow(2000, 100, 1000, 20)).toEqual([96, 109]);
    expect(listWindow(0, 100, 3, 20)).toEqual([0, 3]);
  });
});

describe('keyboard movement', () => {
  const grid = buildGrid(matrix, none, new Set(['routes']));
  // columns: routes.agents, routes.tasks, core, contracts/src; rows: web, domain
  it('starts at the first slot in reading order', () => {
    expect(firstPosition(grid)).toEqual({ column: 0, row: 0 });
    expect(firstPosition(buildGrid({ ...matrix, cells: [] }, none, new Set()))).toBeNull();
  });

  it('moves along a row over empty slots', () => {
    expect(moveFocus(grid, { column: 0, row: 1 }, 'right')).toEqual({ column: 2, row: 1 });
    expect(moveFocus(grid, { column: 3, row: 1 }, 'right')).toEqual({ column: 3, row: 1 });
    expect(moveFocus(grid, { column: 2, row: 1 }, 'left')).toEqual({ column: 0, row: 1 });
  });

  it('moves between rows to the nearest column', () => {
    expect(moveFocus(grid, { column: 1, row: 0 }, 'down')).toEqual({ column: 0, row: 1 });
    expect(moveFocus(grid, { column: 3, row: 1 }, 'up')).toEqual({ column: 1, row: 0 });
    expect(moveFocus(grid, { column: 0, row: 0 }, 'up')).toEqual({ column: 0, row: 0 });
  });

  it('jumps to the ends of a row', () => {
    expect(moveFocus(grid, { column: 2, row: 1 }, 'home')).toEqual({ column: 0, row: 1 });
    expect(moveFocus(grid, { column: 0, row: 1 }, 'end')).toEqual({ column: 3, row: 1 });
  });

  it('finds a cell inside a collapsed group', () => {
    const collapsed = buildGrid(matrix, none, new Set());
    expect(locate(collapsed, 'web:routes.tasks')).toEqual({ column: 0, row: 0 });
    expect(locate(collapsed, 'nope')).toBeNull();
  });
});

describe('impact join', () => {
  const impact: Impact = {
    base: 'HEAD',
    changedFiles: 2,
    deletedFiles: [],
    changedEntities: [],
    changedCells: ['web:routes.agents'],
    impactedCells: [
      { id: 'web:routes.tasks', distance: 2 },
      { id: 'web:routes.agents', distance: 1 },
      { id: 'domain:core', distance: 1 },
    ],
    reached: [],
    reachedTotal: 0,
    unplacedKeys: [],
  };

  it('joins on cell id and lets a changed cell win over an impacted one', () => {
    const marks = joinImpact(impact);
    expect(marks.get('web:routes.agents')).toEqual({ status: 'changed', distance: 0 });
    expect(marks.get('domain:core')).toEqual({ status: 'impacted', distance: 1 });
    expect(marks.has('domain:contracts/src')).toBe(false);
    expect(joinImpact(null).size).toBe(0);
  });

  it('summarises a slot that stands for several cells with the strongest mark', () => {
    const marks = joinImpact(impact);
    expect(slotImpact(['web:routes.tasks', 'web:routes.agents'], marks)).toEqual({ status: 'changed', distance: 0 });
    expect(slotImpact(['web:routes.tasks'], marks)).toEqual({ status: 'impacted', distance: 2 });
    expect(slotImpact(['x'], marks)).toBeNull();
  });

  it('describes the working tree in one line', () => {
    expect(impactSummary(null)).toBe('Impact overlay unavailable');
    expect(impactSummary({ ...impact, changedFiles: 0 })).toBe('No working-tree changes against HEAD');
    expect(impactSummary(impact)).toBe('2 changed files in 1 cell, reaching 3 more (base HEAD)');
  });
});

describe('cursor identity across folding', () => {
  const folded = buildGrid(matrix, none, new Set());
  const open = buildGrid(matrix, none, new Set(['routes']));

  it('keeps the focused cell when columns before it appear', () => {
    // core sits at column 1 when folded and column 2 when routes is open.
    const cursor = cursorOf(folded, { column: 1, row: 1 });
    expect(resolveCursor(open, cursor)).toEqual({ column: 2, row: 1 });
  });

  it('moves focus to the group column when the focused domain folds', () => {
    const cursor = cursorOf(open, { column: 1, row: 0 }); // routes.tasks, web
    expect(resolveCursor(folded, cursor)).toEqual({ column: 0, row: 0 });
  });

  it('moves focus to the first domain of the row when the group unfolds', () => {
    const cursor = cursorOf(folded, { column: 0, row: 1 }); // routes group, domain row
    // routes.tasks has no domain-layer cell, routes.agents does.
    expect(resolveCursor(open, cursor)).toEqual({ column: 0, row: 1 });
    const web = cursorOf(folded, { column: 0, row: 0 });
    expect(resolveCursor(open, web)).toEqual({ column: 0, row: 0 });
  });

  it('falls back to the nearest cell of the group when the row has none', () => {
    const only = buildGrid({ ...matrix, cells: matrix.cells.filter((c) => c.id !== 'domain:routes.agents') }, none, new Set(['routes']));
    const cursor = { key: 'group:routes', group: 'routes', layer: 'domain' };
    expect(resolveCursor(only, cursor)).toEqual({ column: 0, row: 0 });
  });

  it('is null when the identity is gone for good', () => {
    const cursor = { key: 'domain:core', group: 'core', layer: 'domain' };
    expect(resolveCursor(buildGrid(matrix, { text: 'tasks', language: null }, new Set()), cursor)).toBeNull();
  });
});

describe('dropped cells and keys', () => {
  it('counts only cells on known layers and reports the rest as dropped', () => {
    const orphan = { ...matrix, cells: [...matrix.cells, cell('ghost', 'lost', [rust('z')])] };
    const grid = buildGrid(orphan, none, new Set());
    expect(grid.visibleCells).toBe(5);
    expect(grid.dropped).toBe(1);
    expect(grid.columns.map((column) => column.label)).not.toContain('lost');
  });

  it('maps keys to actions and ignores g with a modifier', () => {
    const plain = { ctrl: false, meta: false, alt: false };
    expect(keyAction('g', plain)).toBe('fold');
    expect(keyAction('G', plain)).toBe('fold');
    expect(keyAction('g', { ...plain, ctrl: true })).toBeNull();
    expect(keyAction('g', { ...plain, meta: true })).toBeNull();
    expect(keyAction('g', { ...plain, alt: true })).toBeNull();
    expect(keyAction('ArrowLeft', plain)).toBe('left');
    expect(keyAction('Enter', plain)).toBe('activate');
    expect(keyAction('x', plain)).toBeNull();
  });

  it('lets Escape in a text field clear or blur it instead of closing the inspector', () => {
    expect(escapeAction('INPUT', 'abc')).toBe('clear');
    expect(escapeAction('INPUT', '')).toBe('blur');
    expect(escapeAction('SELECT', '')).toBe('blur');
    expect(escapeAction('DIV', '')).toBe('close');
  });
});

describe('edges, scale and polling', () => {
  it('lists incoming and outgoing links of a cell, heaviest first', () => {
    const links = cellLinks(matrix, 'web:routes.agents');
    expect(links.outgoing).toEqual([{ cellId: 'domain:core', kind: 'uses', weight: 2 }]);
    expect(links.incoming).toEqual([
      { cellId: 'domain:core', kind: 'calls', weight: 5 },
      { cellId: 'web:routes.tasks', kind: 'uses', weight: 1 },
    ]);
    expect(cellLinks(matrix, 'missing')).toEqual({ outgoing: [], incoming: [] });
  });

  it('scales heat between 0 and 1', () => {
    expect(heat(0, 100)).toBe(0);
    expect(heat(100, 100)).toBe(1);
    expect(heat(25, 100)).toBe(0.5);
    expect(heat(500, 100)).toBe(1);
  });

  it('backs off 1 s, 2 s, 4 s, 8 s and then holds at 10 s', () => {
    expect([0, 1, 2, 3, 4, 20].map(backoffDelay)).toEqual([1000, 2000, 4000, 8000, 10000, 10000]);
  });
});
