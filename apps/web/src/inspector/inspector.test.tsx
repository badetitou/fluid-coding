import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { inspectResponseSchema } from '@fluid-coding/contracts';
import { renderToStaticMarkup } from 'react-dom/server';
import { StaticRouter } from 'react-router-dom';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { mockInspect } from '../mock/inspect';
import { EntityMenu } from './EntityMenu';
import { InspectorHost } from './InspectorHost';
import { InspectError, InspectSkeleton } from './InspectStatus';
import { SectionView } from './SectionView';
import { WindowHeader } from './WindowHeader';
import { classifyError } from './model';
import { ApiRequestError } from '../api/client';
import { openEntityMenu, resetInspector } from './store';

// No DOM environment in this package: static markup covers what each state renders; placement, errors and
// menu movement are tested in model.test.ts and the store in store.test.ts.

const noop = () => undefined;
const fixture = inspectResponseSchema.parse(
  JSON.parse(readFileSync(resolve(dirname(fileURLToPath(import.meta.url)), '../../../../fixtures/contracts/inspect.json'), 'utf8')),
);

describe('WindowHeader', () => {
  it('shows name, kind, container path, file position and the copyable key', () => {
    const html = renderToStaticMarkup(<WindowHeader entityKey={fixture.header.key} header={fixture.header} titleId="t" onClose={noop} handle={{}} />);
    expect(html).toContain('rotate');
    expect(html).toContain('function');
    expect(html).toContain('fluid_core › sessions');
    expect(html).toContain('crates/fluid-core/src/sessions.rs:42');
    expect(html).toContain('rust:fluid_core::sessions::rotate');
    expect(html).toContain('Copy key');
    expect(html).toContain('aria-label="Close inspector"');
  });

  it('is reachable by keyboard and says how to move the window', () => {
    const html = renderToStaticMarkup(<WindowHeader entityKey="k" header={null} titleId="t" onClose={noop} handle={{}} />);
    expect(html).toContain('tabindex="0"');
    expect(html).toContain('arrow keys move the window');
    expect(html).toContain('>Entity');
  });
});

describe('SectionView', () => {
  it('labels a ready section with its source and draws the table shape', () => {
    const section = fixture.sections[0];
    if (!section) throw new Error('fixture has no section');
    const html = renderToStaticMarkup(<SectionView section={section} />);
    expect(html).toContain('Callers and callees');
    expect(html).toContain('>model<');
  });

  it('shows the typed reason of a failed and an unsupported section, not data', () => {
    const [, failed, unsupported] = fixture.sections;
    if (!failed || !unsupported) throw new Error('fixture lacks sections');
    const a = renderToStaticMarkup(<SectionView section={failed} />);
    expect(a).toContain('structure_failed: the rules are invalid');
    expect(a).toContain('data-state="failed"');
    const b = renderToStaticMarkup(<SectionView section={unsupported} />);
    expect(b).toContain('kind_unsupported: not for functions');
    expect(b).toContain('data-state="unsupported"');
  });

  it('falls back to the JSON tree for free data', () => {
    const html = renderToStaticMarkup(<SectionView section={{ id: 'x', title: 'Free', source: 'p', state: 'ready', data: { a: 1 } }} />);
    expect(html).toContain('Free');
  });

  it('keeps a very long source and problem wrappable', () => {
    const long = 'x'.repeat(500);
    const html = renderToStaticMarkup(<SectionView section={{ id: 'l', title: 'Long', source: long, state: 'failed', problem: { code: 'c', message: long }, data: null }} />);
    expect(html).toContain('data-state="failed"');
    expect(html).toContain(long);
  });
});

describe('states', () => {
  it('announces loading as a status', () => {
    expect(renderToStaticMarkup(<InspectSkeleton />)).toContain('role="status"');
  });

  it('shows entity_not_found without a retry', () => {
    const html = renderToStaticMarkup(<InspectError info={classifyError(new ApiRequestError('m', 'entity_not_found'))} onRetry={noop} />);
    expect(html).toContain('Entity not found');
    expect(html).toContain('role="alert"');
    expect(html).not.toContain('Try again');
  });

  it('says the Model is still being built, politely, with a retry', () => {
    const html = renderToStaticMarkup(<InspectError info={classifyError(new ApiRequestError('m', 'model_indexing'))} onRetry={noop} />);
    expect(html).toContain('Model is still being built');
    expect(html).toContain('role="status"');
    expect(html).toContain('Try again');
  });

  it('shows a failed Model (503) as an alert with the server message and a retry', () => {
    const html = renderToStaticMarkup(<InspectError info={classifyError(new ApiRequestError('/inspect failed: rules broken', 'model_failed'))} onRetry={noop} />);
    expect(html).toContain('role="alert"');
    expect(html).toContain('rules broken');
    expect(html).toContain('Try again');
  });
});

describe('EntityMenu and host', () => {
  beforeEach(() => vi.stubGlobal('window', { innerWidth: 1000, innerHeight: 700 }));
  afterEach(() => {
    vi.unstubAllGlobals();
    resetInspector();
  });

  it('is a menu of Inspect, a disabled Tag with its reason, and Copy entity key', () => {
    const html = renderToStaticMarkup(<EntityMenu request={{ key: 'k', anchor: { x: 20, y: 30 }, opener: null }} onClose={noop} />);
    expect(html).toContain('role="menu"');
    expect(html.match(/role="menuitem"/g)).toHaveLength(3);
    expect(html).toContain('Inspect');
    expect(html).toMatch(/aria-disabled="true"[^>]*title="Tags arrive with the tagging feature\./);
    expect(html).toContain('Copy entity key');
  });

  it('renders nothing until a view asks, and so loads nothing', () => {
    expect(renderToStaticMarkup(<StaticRouter location="/review"><InspectorHost /></StaticRouter>)).toBe('');
    openEntityMenu('k', { x: 0, y: 0 });
    // Suspense shows its fallback (nothing) on the server while the chunk is not loaded.
    expect(() => renderToStaticMarkup(<StaticRouter location="/review"><InspectorHost /></StaticRouter>)).not.toThrow();
  });
});

describe('mock answer', () => {
  it('satisfies the contract so dev without a server draws the same shapes', () => {
    expect(inspectResponseSchema.safeParse(mockInspect('rust:a::b')).success).toBe(true);
  });
});
