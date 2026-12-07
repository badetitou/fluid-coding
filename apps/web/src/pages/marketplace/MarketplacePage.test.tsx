import { renderToStaticMarkup } from 'react-dom/server';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { MarketplaceState } from './useMarketplace';
import { MarketplacePage } from './MarketplacePage';

const state = vi.hoisted(() => ({ current: {} as Record<string, unknown> }));

vi.mock('./useMarketplace', () => ({
  useMarketplace: () => state.current,
}));

const idle: MarketplaceState = {
  view: {
    catalogUrl: 'https://plugins.example.com/catalog.json',
    pluginSettings: { structure: { showAllNodes: false } },
    plugins: [
      {
        id: 'core-structure',
        version: '1.2.0',
        description: 'Structure tab.',
        source: 'https://plugins.example.com/core-structure/plugin.json',
        checksum: '6c2609b6d48480147dc33266e0c4ce46d4f467b5d4a8112a47b79c384015044e',
        installed: true,
        installedVersion: '1.2.0',
        enabled: true,
      },
      {
        id: 'session-digest',
        version: '0.3.1',
        description: 'Session summary.',
        source: 'https://plugins.example.com/session-digest/plugin.json',
        checksum: '2a35ac92592545aba95a55bc551f1edc8eb735c2c6e8176fb805f5f57a29c2ed',
        installed: false,
        installedVersion: null,
        enabled: false,
      },
    ],
    builtins: [
      { id: 'workspace:git', label: 'Git workspace', kind: 'workspace', version: '1.0.0', enabled: true, required: true },
      { id: 'forge:gitlab', label: 'GitLab', kind: 'forge', version: '1.0.0', enabled: false, required: false },
    ],
  },
  loading: false,
  loadError: null,
  busyId: null,
  actionError: null,
  reload: () => undefined,
  install: () => undefined,
  setEnabled: () => undefined,
};

function render(overrides: Partial<MarketplaceState>): string {
  state.current = { ...idle, ...overrides };
  return renderToStaticMarkup(<MarketplacePage />);
}

describe('MarketplacePage', () => {
  beforeEach(() => {
    state.current = {};
  });

  it('shows a loading status while the catalog loads', () => {
    const html = render({ view: null, loading: true });
    expect(html).toContain('role="status"');
    expect(html).toContain('Loading plugins');
  });

  it('shows an alert with a retry button when the catalog cannot be loaded', () => {
    const html = render({ view: null, loading: false, loadError: 'catalog unreachable' });
    expect(html).toContain('role="alert"');
    expect(html).toContain('catalog unreachable');
    expect(html).toContain('Try again');
  });

  it('explains the empty state when the project names no catalog', () => {
    const html = render({
      view: { catalogUrl: null, plugins: [], builtins: [], pluginSettings: { structure: { showAllNodes: false } } },
    });
    expect(html).toContain('No plugins to show');
    expect(html).toContain('catalogUrl');
  });

  it('lists each plugin with an install action and a keyboard-reachable enable switch', () => {
    const html = render({});
    expect(html).toContain('aria-label="Plugins"');
    expect(html).toContain('role="switch" class="plugin-switch" aria-checked="true"');
    expect(html).toMatch(/disabled=""[^>]*aria-label="Installed core-structure"/);
    expect(html).toContain('aria-label="Install session-digest"');
    expect(html).toMatch(/aria-label="Enabled: session-digest"[^>]*disabled=""/);
    expect(html).toContain('<button type="button"');
  });

  it('lists built-ins by port with a switch each, the required one locked on', () => {
    const html = render({});
    expect(html).toContain('aria-label="Built-in Workspace"');
    expect(html).toContain('aria-label="Built-in Forges"');
    expect(html).toMatch(/aria-checked="true"[^>]*aria-label="Enabled: workspace:git"[^>]*disabled=""/);
    expect(html).toMatch(/aria-checked="false"[^>]*aria-label="Enabled: forge:gitlab"(?![^>]*disabled)/);
    expect(html).toContain('Required');
  });

  it('still lists built-ins when the project names no catalog', () => {
    const html = render({ view: { ...idle.view!, catalogUrl: null, plugins: [] } });
    expect(html).toContain('Enabled: forge:gitlab');
    expect(html).toContain('No plugins to show');
  });

  it('surfaces a failed action next to the list', () => {
    const html = render({ actionError: 'checksum mismatch: the catalog expects a' });
    expect(html).toContain('checksum mismatch');
    expect(html).toContain('plugin-list');
  });
});
