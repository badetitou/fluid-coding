import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { CellInspector } from './CellInspector';
import { MatrixView } from './MatrixView';
import { StructureStatus } from './StructureStatus';
import { VirtualList } from './VirtualList';
import type { Impact, Matrix } from './model';

// No DOM environment in this package: static markup covers what each state renders; the pure logic that
// drives interaction (grouping, windowing, keyboard movement) is tested in model.test.ts.

const noop = () => undefined;
const status = (resource: Parameters<typeof StructureStatus>[0]['resource']) =>
  renderToStaticMarkup(<StructureStatus resource={resource} onRetry={noop} subject="matrix" />);

describe('StructureStatus', () => {
  it('announces loading and indexing as polite status with the attempt count', () => {
    expect(status({ phase: 'loading', attempt: 0 })).toContain('role="status"');
    const indexing = status({ phase: 'indexing', attempt: 2 });
    expect(indexing).toContain('Building the project Model');
    expect(indexing).toContain('Checked 3 times');
    expect(status({ phase: 'indexing', attempt: 0 })).toContain('Checked 1 time;');
  });

  it('names an unsupported project and keeps the server message', () => {
    const html = status({ phase: 'unsupported', data: { state: 'unsupported', problem: { code: 'structure_language_unsupported', message: 'no supported language in the model' } } });
    expect(html).toContain('No supported language');
    expect(html).toContain('no supported language in the model');
  });

  it('shows the problem code and message of a failure as an alert with a retry', () => {
    const html = status({ phase: 'failed', data: { state: 'failed', problem: { code: 'structure_rules_parse', message: 'bad toml at line 3' } } });
    expect(html).toContain('role="alert"');
    expect(html).toContain('structure_rules_parse: bad toml at line 3');
    expect(html).toContain('Try again');
  });

  it('shows a transport error with a retry', () => {
    const html = status({ phase: 'error', message: '503 Service Unavailable' });
    expect(html).toContain('503 Service Unavailable');
    expect(html).toContain('Try again');
  });
});

const members = Array.from({ length: 1200 }, (_, index) => `model rust . . src/\`m.rs\`/Item${index}#`);
const matrix: Matrix = {
  languages: [
    { language: 'rust', tier: 'dedicated', skipped: 0 },
    { language: 'python', tier: 'generic', skipped: 4 },
  ],
  layers: [{ id: 'web', label: 'web', order: 1 }, { id: 'domain', label: 'domain', order: 2 }],
  domains: ['routes.agents', 'routes.tasks', 'a.very.long.domain.name.that.must.wrap.instead.of.overflowing/and/more'],
  cells: [
    { id: 'web:routes.agents', layer: 'web', domain: 'routes.agents', size: 1200, members },
    { id: 'web:routes.tasks', layer: 'web', domain: 'routes.tasks', size: 1, members: [members[0] ?? ''] },
    { id: 'domain:a.very.long.domain.name.that.must.wrap.instead.of.overflowing/and/more', layer: 'domain', domain: 'a.very.long.domain.name.that.must.wrap.instead.of.overflowing/and/more', size: 3, members: members.slice(0, 3) },
  ],
  edges: [],
  kindEdges: [{ from: 0, to: 2, kind: 'uses', weight: 7 }],
  placed: 1204,
};
const impact: Impact = { base: 'HEAD', changedFiles: 1, deletedFiles: [], changedEntities: [], changedCells: ['web:routes.agents'], impactedCells: [{ id: 'domain:a.very.long.domain.name.that.must.wrap.instead.of.overflowing/and/more', distance: 2 }], reached: [], reachedTotal: 0, unplacedKeys: [] };
const view = (m: Matrix, i: Impact | null) => renderToStaticMarkup(<MatrixView matrix={m} impact={i} />);

describe('MatrixView', () => {
  it('has no title and no facts row: the review bar names the tab', () => {
    const html = view(matrix, null);
    expect(html).not.toContain('<h2');
    expect(html).not.toContain('rules: builtin');
    expect(html).not.toContain('model:2');
    expect(html).not.toContain('placed');
  });

  it('declares the impact overlay as a header switch, since it is the only one', () => {
    const html = view(matrix, impact);
    expect(html).toContain('aria-label="View settings"');
    expect(html).toContain('role="switch"');
    expect(html).toContain('Impact overlay');
  });

  it('renders a grid with group columns collapsed and a language filter from the report', () => {
    const html = view(matrix, null);
    expect(html).toContain('role="grid"');
    expect(html).toContain('aria-colcount="3"');
    expect(html).toContain('Expand group routes');
    expect(html).toContain('<option value="python">python</option>');
  });

  it('joins the impact overlay on cell id and labels it in text, not only colour', () => {
    const html = view(matrix, impact);
    expect(html).toContain('data-impact="impacted"');
    expect(html).toContain('impacted, 2 hops');
    expect(html).toContain('Impact overlay');
    expect(html).toContain('1 changed file in 1 cell, reaching 1 more (base HEAD)');
  });

  it('keeps long domain names in a header that wraps and carries the full name as a title', () => {
    expect(view(matrix, null)).toContain('title="a.very.long.domain.name.that.must.wrap.instead.of.overflowing/and/more"');
  });

  it('counts only drawn cells and says how many sit on an unlisted layer', () => {
    const orphan: Matrix = { ...matrix, cells: [...matrix.cells, { id: 'ghost:x', layer: 'ghost', domain: 'x', size: 1, members: [] }] };
    const html = view(orphan, null);
    expect(html).toContain('3 of 4 cells');
    expect(html).toContain('1 on layers the matrix does not list, not shown');
  });

  it('says so when the matrix is empty', () => {
    const html = view({ ...matrix, cells: [], domains: [] }, null);
    expect(html).toContain('The matrix is empty');
    expect(html).not.toContain('role="grid"');
  });

  it('disables the overlay switch when nothing changed', () => {
    const html = view(matrix, { ...impact, changedCells: [], impactedCells: [], changedFiles: 0 });
    expect(html).toMatch(/<input type="checkbox" role="switch" disabled=""/);
  });
});

describe('CellInspector and VirtualList', () => {
  it('renders only a window of a 1200 member cell', () => {
    const html = renderToStaticMarkup(<CellInspector matrix={matrix} cellId="web:routes.agents" mark={null} onClose={noop} onSelect={noop} />);
    expect(html).toContain('Members <span class="inspector-count">1200</span>');
    expect(html.match(/role="option"/g)?.length).toBeLessThan(40);
    expect(html).toContain('Outgoing');
    expect(html).toContain('uses ×7');
  });

  it('is one tab stop with the cursor in aria-activedescendant', () => {
    const html = renderToStaticMarkup(<VirtualList items={['a', 'b']} rowHeight={20} label="Things" renderRow={(item) => item} />);
    expect(html).toContain('role="listbox"');
    expect(html).toContain('tabindex="0"');
    expect(html).toMatch(/aria-activedescendant="[^"]+-0"/);
    expect(renderToStaticMarkup(<VirtualList items={[]} rowHeight={20} label="Empty" renderRow={() => null} />)).not.toContain('aria-activedescendant');
  });
});
