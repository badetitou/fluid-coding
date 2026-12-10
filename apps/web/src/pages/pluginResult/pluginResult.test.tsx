import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import type { ReviewTabEntry } from '@fluid-coding/contracts';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { MetricsView } from './MetricsView';
import PluginResultPage from './PluginResultPage';
import { PluginResultStatus } from './PluginResultStatus';
import { ResultBody } from './ResultBody';
import { TableView } from './TableView';
import { TreeView } from './TreeView';
import { buildTree, problemOf } from './model';
import type { Answer, PluginResource } from './usePluginResult';

// No DOM environment in this package: static markup covers what each state renders; the pure logic
// (shape detection, bounds) is tested in model.test.ts.

const noop = () => undefined;
const status = (resource: PluginResource) => renderToStaticMarkup(<PluginResultStatus resource={resource} onRetry={noop} />);
const answer = (state: Answer['state'], data: unknown): Answer => ({ state, data, problem: problemOf(data) });

describe('PluginResultStatus', () => {
  it('announces loading and indexing as polite status with the attempt count', () => {
    expect(status({ phase: 'loading', attempt: 0 })).toContain('role="status"');
    const indexing = status({ phase: 'indexing', attempt: 1 });
    expect(indexing).toContain('Building the project Model');
    expect(indexing).toContain('Checked 2 times');
  });

  it('shows the plugin message of a failure as an alert with a retry', () => {
    const data = { code: 'process_crashed', message: 'exit status 3: boom' };
    const html = status({ phase: 'failed', data: answer('failed', data) });
    expect(html).toContain('role="alert"');
    expect(html).toContain('The analysis failed');
    expect(html).toContain('process_crashed: exit status 3: boom');
    expect(html).toContain('Try again');
  });

  it('says so when a failure carries no message', () => {
    expect(status({ phase: 'failed', data: answer('failed', null) })).toContain('gave no message');
  });

  it('names an unsupported answer and keeps the reason', () => {
    const html = status({ phase: 'unsupported', data: answer('unsupported', { message: 'no Rust in this project' }) });
    expect(html).toContain('does not support the project');
    expect(html).toContain('no Rust in this project');
  });

  it('shows a transport error with a retry', () => {
    const html = status({ phase: 'error', message: '503 Service Unavailable' });
    expect(html).toContain('503 Service Unavailable');
    expect(html).toContain('Try again');
  });
});

describe('MetricsView', () => {
  const items = [
    { label: 'Entities', value: '1,240', unit: undefined },
    { label: 'Build time', value: '4.2', unit: 's' },
  ];

  it('draws a card per item with its unit', () => {
    const html = renderToStaticMarkup(<MetricsView items={items} total={2} />);
    expect(html).toContain('Entities');
    expect(html).toContain('1,240');
    expect(html).toContain(' s</span>');
    expect(html).not.toContain('Showing the first');
  });

  it('says how many items were left out', () => {
    expect(renderToStaticMarkup(<MetricsView items={items} total={250} />)).toContain('Showing the first 2 of 250 metrics.');
  });
});

describe('TableView', () => {
  const rows = Array.from({ length: 5000 }, (_, index) => [`src/file${index}.rs`, index, index % 2 === 0, null]);
  const html = renderToStaticMarkup(<TableView columns={['Path', 'Lines', 'Changed', 'Owner']} rows={rows} totalRows={12000} totalColumns={4} />);

  it('keeps only the visible rows in the DOM and names the table', () => {
    expect(html).toContain('role="listbox"');
    expect(html).toContain('aria-label="Table of 12,000 rows, columns Path, Lines, Changed, Owner"');
    expect((html.match(/role="option"/g) ?? []).length).toBeLessThan(40);
    expect(html).toContain('src/file0.rs');
    expect(html).not.toContain('src/file4999.rs');
  });

  it('labels each cell for a screen reader and shows an empty cell as a dash', () => {
    expect(html).toContain('<span class="sr-only">Path: </span>');
    expect(html).toContain('data-kind="null"');
    expect(html).toContain('—');
  });

  it('says how many rows were left out', () => {
    expect(html).toContain('Showing the first 5,000 of 12,000 rows.');
  });

  it('says how many columns were left out', () => {
    const wide = renderToStaticMarkup(<TableView columns={['a']} rows={[['x']]} totalRows={1} totalColumns={45} />);
    expect(wide).toContain('Showing the first 1 of 45 columns.');
  });
});

describe('TreeView', () => {
  it('draws objects as details, open for the first two levels, and scalars as text', () => {
    const html = renderToStaticMarkup(<TreeView tree={buildTree({ name: 'x', nested: { a: [1, 2] } })} />);
    expect(html.match(/<details open=""/g)).toHaveLength(2);
    expect(html.match(/<details /g)).toHaveLength(3);
    expect(html).toMatch(/<summary[^>]*>.*?>data<\/span>/);
    expect(html).toMatch(/<summary[^>]*>.*?>a<\/span>/);
    expect(html).toContain('&quot;x&quot;');
  });

  it('never turns plugin text into markup', () => {
    const html = renderToStaticMarkup(<TreeView tree={buildTree({ '<img src=x onerror=alert(1)>': '<script>alert(1)</script>' })} />);
    expect(html).not.toContain('<script>');
    expect(html).not.toContain('<img');
    expect(html).toContain('&lt;script&gt;');
  });

  it('counts what the bounds left out', () => {
    const html = renderToStaticMarkup(<TreeView tree={buildTree(Array.from({ length: 1000 }, (_, i) => i))} />);
    expect(html).toContain('and 801 more entries not shown');
    expect(html).toContain('801 entries left out');
  });
});

// There is no DOM here, so focus itself cannot be observed. What keeps it is structural, and is
// pinned: the body is a stable focus target, it is not keyed by phase (a key would remount it and
// drop the focused retry button to <body>), and "Run again" never becomes `disabled`.
describe('PluginResultPage focus', () => {
  const tab: ReviewTabEntry = {
    id: 'refstats-report',
    title: 'Reference stats',
    version: '1.0.0',
    source: 'installed',
    bound: true,
    renderer: 'plugin-result',
    binding: { analysis: 'refstats', result: 'report' },
  };
  const html = renderToStaticMarkup(<PluginResultPage tab={tab} />);

  it('has a body that can take programmatic focus', () => {
    expect(html).toMatch(/<div class="[^"]*" tabindex="-1" role="region" aria-label="Result">/);
  });

  it('keeps "Run again" focusable while loading', () => {
    const button = html.match(/<button[^>]*>Run again<\/button>/)?.[0] ?? '';
    expect(button).toContain('aria-disabled="true"');
    expect(button).not.toMatch(/ disabled[ =>]/);
  });

  it('does not key the body by phase', () => {
    const source = readFileSync(resolve(dirname(fileURLToPath(import.meta.url)), 'PluginResultPage.tsx'), 'utf8');
    expect(source).not.toMatch(/key=\{resource\.phase\}/);
  });
});

describe('ResultBody', () => {
  it('draws a metrics shape and keeps the raw data one click away', () => {
    const html = renderToStaticMarkup(<ResultBody data={{ view: 'metrics', items: [{ label: 'Files', value: 12 }], root: '/work/repo' }} />);
    expect(html).toContain('Files');
    expect(html).toContain('Raw data');
    // The raw tree mounts when the disclosure opens, so the root path is not in the closed markup.
    expect(html).not.toContain('/work/repo');
  });

  it('draws a table shape', () => {
    const html = renderToStaticMarkup(<ResultBody data={{ view: 'table', columns: ['Kind', 'Entities'], rows: [['function', 3]] }} />);
    expect(html).toContain('role="listbox"');
    expect(html).toContain('function');
  });

  it('falls back on the tree for a malformed shape and for free data', () => {
    const bad = renderToStaticMarkup(<ResultBody data={{ view: 'table', columns: ['a', 'b'], rows: [[1]] }} />);
    expect(bad).toContain('aria-label="Plugin data"');
    expect(bad).not.toContain('role="listbox"');
    expect(renderToStaticMarkup(<ResultBody data={{ entities: 2 }} />)).toContain('aria-label="Plugin data"');
  });

  it('says so when the data is empty', () => {
    for (const data of [null, {}, [], { view: 'metrics', items: [] }, { view: 'table', columns: ['a'], rows: [] }]) {
      const html = renderToStaticMarkup(<ResultBody data={data} />);
      expect(html).toContain('Nothing to show');
      expect(html).toContain('role="status"');
    }
  });
});
