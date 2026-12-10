import { PassThrough } from 'node:stream';
import type { ReactElement } from 'react';
import { renderToPipeableStream } from 'react-dom/server';
import { MemoryRouter, Outlet, Route, Routes } from 'react-router-dom';
import type { ReviewTabCatalog, ReviewTabEntry } from '@fluid-coding/contracts';
import { describe, expect, it, vi } from 'vitest';
import { mockReviewTabs } from '../../mock/reviewTabs';
import { ReviewTabRoute } from './ReviewTabRoute';

// The renderers are lazy pages; each stands in as a marker so the test sees which one was picked.
vi.mock('../ChangesPage', () => ({ ChangesPage: () => <p>renderer:changes</p> }));
vi.mock('../SessionAnalysisPage', () => ({ default: () => <p>renderer:session-analysis</p> }));
vi.mock('../structure/MatrixPage', () => ({ default: () => <p>renderer:structure-matrix</p> }));
vi.mock('../structure/GraphPage', () => ({ default: () => <p>renderer:structure-graph</p> }));
vi.mock('../map/MapTab', () => ({ default: () => <p>renderer:architectural-map</p> }));
// The plugin-result renderer reads its tab's binding; the marker echoes it.
vi.mock('../pluginResult/PluginResultPage', () => ({
  default: ({ tab }: { tab: ReviewTabEntry }) => (
    <p>renderer:plugin-result {tab.binding && 'analysis' in tab.binding ? `${tab.binding.analysis}.${tab.binding.result}` : ''}</p>
  ),
}));

/** Renders to HTML and waits for every lazy renderer to resolve. */
function renderAll(element: ReactElement): Promise<string> {
  return new Promise((resolve, reject) => {
    const chunks: Buffer[] = [];
    const sink = new PassThrough();
    sink.on('data', (chunk: Buffer) => chunks.push(chunk));
    sink.on('end', () => resolve(Buffer.concat(chunks).toString('utf8')));
    const stream = renderToPipeableStream(element, {
      onAllReady: () => stream.pipe(sink),
      onError: reject,
    });
  });
}

function page(catalog: ReviewTabCatalog, path: string): Promise<string> {
  return renderAll(
    <MemoryRouter initialEntries={[path]}>
      <Routes>
        <Route path="/review" element={<Outlet context={catalog} />}>
          <Route path=":tab" element={<ReviewTabRoute />} />
        </Route>
      </Routes>
    </MemoryRouter>,
  );
}

const installedGraph: ReviewTabEntry = {
  id: 'my-graph',
  title: 'My graph',
  version: '1.0.0',
  source: 'installed',
  bound: true,
  renderer: 'structure-graph',
  binding: { analysis: 'structure', result: 'graph' },
};
const unbound: ReviewTabEntry = {
  id: 'nope-view',
  title: 'Nope',
  version: '1.0.0',
  source: 'installed',
  bound: false,
  unboundReason: 'analysis `nope` is not registered',
};
const pluginTab: ReviewTabEntry = {
  id: 'refstats-report',
  title: 'Reference stats',
  version: '1.0.0',
  source: 'installed',
  bound: true,
  renderer: 'plugin-result',
  binding: { analysis: 'refstats', result: 'report' },
};
const catalog: ReviewTabCatalog = { tabs: [...mockReviewTabs.tabs, installedGraph, pluginTab, unbound], errors: [] };

describe('ReviewTabRoute', () => {
  it('renders an unbound tab with its reason instead of a renderer', async () => {
    const html = await page(catalog, '/review/nope-view');
    expect(html).toContain('Nope is not available');
    expect(html).toContain('analysis `nope` is not registered');
    expect(html).not.toContain('renderer:');
  });

  it('gives a bound installed view the renderer its manifest picked', async () => {
    const html = await page(catalog, '/review/my-graph');
    expect(html).toContain('renderer:structure-graph');
    expect(html).not.toContain('renderer:structure-matrix');
  });

  it('draws a plugin analysis result with the plugin-result renderer, given its binding', async () => {
    const html = await page(catalog, '/review/refstats-report');
    expect(html).toContain('renderer:plugin-result');
    expect(html).toContain('refstats.report');
  });

  it('renders each built-in tab with its own renderer', async () => {
    expect(await page(catalog, '/review/structure-matrix')).toContain('renderer:structure-matrix');
    expect(await page(catalog, '/review/analysis')).toContain('renderer:session-analysis');
    expect(await page(catalog, '/review/architectural-map')).toContain('renderer:architectural-map');
  });
});
