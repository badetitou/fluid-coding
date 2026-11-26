import { renderToStaticMarkup } from 'react-dom/server';
import { MemoryRouter } from 'react-router-dom';
import { describe, expect, it } from 'vitest';
import type { HealthSnapshot } from '../app/health';
import { mockWorkspace } from '../data/mockWorkspace';
import { StatusBarView } from './StatusBarView';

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
  symbols: 128,
  cells: 12,
  layers: 4,
  domains: 3,
  tags: 17,
  tasks: 5,
  changedFileCount: 2,
};

function markup(mode: 'mock' | 'server', snapshot: HealthSnapshot | null = health): string {
  return renderToStaticMarkup(
    <MemoryRouter>
      <StatusBarView
        workspace={{ ...mockWorkspace, source: snapshot ? 'real' : 'mock', health: snapshot, warnings: snapshot ? snapshot.warnings : [] }}
        mode={mode}
        refreshing={false}
        refreshError={null}
        onRefresh={() => undefined}
      />
    </MemoryRouter>,
  );
}

describe('status bar', () => {
  it('makes every server-backed item navigable or expandable', () => {
    const html = markup('server');

    expect(html).toContain('<details class="status-details"');
    expect(html).toContain('fluid-server · ok');
    expect(html).toContain('href="/setup"');
    expect(html).not.toContain('Change the connected project');
    expect(html).not.toContain('128 symbols · 12 cells');
    expect(html).not.toContain('Open the indexed code map');
    expect(html).toContain('git not found');
    expect(html).toContain('Refresh from server');
    expect(html).not.toContain('href="/changes"');
    expect(html).not.toContain('href="/tags"');
    expect(html).not.toContain('href="/tasks"');
    expect(html).not.toContain('FAF budget');
    expect(html).not.toContain('fluid-server · online');
  });

  it('says there is no server instead of showing demo numbers as facts', () => {
    const html = markup('mock', null);

    expect(html).toContain('no server · local demo');
    expect(html).toContain('demo fixtures, no server connected');
    expect(html).not.toContain('href="/changes"');
    expect(html).not.toContain('href="/tags"');
    expect(html).not.toContain('href="/tasks"');
    expect(html).not.toContain('Refresh from server');
    expect(html).not.toContain('is-online');
  });
});
