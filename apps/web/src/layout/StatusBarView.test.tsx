import { renderToStaticMarkup } from 'react-dom/server';
import { MemoryRouter } from 'react-router-dom';
import { describe, expect, it } from 'vitest';
import type { HealthSnapshot } from '../app/health';
import { mockWorkspace } from '../data/mockWorkspace';
import { StatusBarView } from './StatusBarView';
import { StatusPanel } from './StatusPanel';

const health: HealthSnapshot = {
  status: 'ok',
  service: 'fluid-server',
  version: '0.1.0',
  contract: 1,
  dataSource: 'real',
  generation: 'real:atlas',
  projectId: 'atlas',
  projectCount: 3,
  warnings: ['git not found'],
  tasks: 5,
  changedFileCount: 2,
};

function workspaceFor(snapshot: HealthSnapshot | null) {
  return { ...mockWorkspace, source: snapshot ? ('real' as const) : ('mock' as const), health: snapshot, warnings: snapshot ? snapshot.warnings : [] };
}

/** The bar (trigger and warning button) plus the panel body, which the popover only mounts when open. */
function markup(mode: 'mock' | 'server', snapshot: HealthSnapshot | null = health): string {
  const workspace = workspaceFor(snapshot);
  return renderToStaticMarkup(
    <MemoryRouter>
      <StatusBarView workspace={workspace} mode={mode} />
      <StatusPanel workspace={workspace} mode={mode} onNavigate={() => undefined} />
    </MemoryRouter>,
  );
}

describe('status bar', () => {
  it('keeps the index warning beside fluid-server on the left', () => {
    const html = markup('server');

    expect(html).toContain('aria-haspopup="dialog"');
    expect([...html.matchAll(/aria-label="Workspace status"/g)]).toHaveLength(1);
    expect(html.indexOf('fluid-server · ok')).toBeLessThan(html.indexOf('index warning · 1'));
    expect(html).toContain('href="/setup"');
    expect(html).toContain('git not found');
  });

  it('never offers a refresh in the status bar or its panel', () => {
    const html = markup('server');

    expect(html).not.toMatch(/[Rr]efresh/);
    expect(html).not.toContain('status-panel-error');
  });

  it('shows only the facts the server reported', () => {
    const html = markup('server');

    expect(html).not.toContain('Change the connected project');
    expect(html).not.toContain('128 symbols · 12 cells');
    expect(html).not.toContain('Open the indexed code map');
    expect(html).not.toContain('href="/changes"');
    expect(html).not.toContain('href="/tags"');
    expect(html).not.toContain('href="/tasks"');
    expect(html).not.toContain('FAF budget');
    expect(html).not.toContain('fluid-server · online');
  });

  it('says there is no server instead of showing demo numbers as facts', () => {
    const html = markup('mock', null);

    expect(html).toContain('no server · local demo');
    // The facts sit in the collapsed Details section; their text is covered by statusModel.test.ts.
    expect(html).toContain('No index warnings.');
    expect(html).not.toContain('href="/changes"');
    expect(html).not.toContain('href="/tags"');
    expect(html).not.toContain('href="/tasks"');
    expect(html).not.toContain('status-warning');
    expect(html).not.toMatch(/[Rr]efresh/);
    expect(html).not.toContain('is-online');
  });
});

describe('status bar at narrow width', () => {
  it('keeps the left group on one line below 720px', () => {
    const out = markup('mock', null);
    expect(out).toContain('max-[720px]:flex-nowrap');
    expect(out).toContain('max-[720px]:whitespace-nowrap');
    expect(out).toContain('max-[720px]:shrink-0');
  });
});
