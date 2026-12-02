import type { MarketplacePlugin, MarketplaceView } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import { catalogLine, emptyReason, pluginAction, pluginStatus, withEnabled, withInstalled } from './model';

const base: MarketplacePlugin = {
  id: 'core-structure',
  version: '1.2.0',
  description: 'Structure tab.',
  source: 'https://plugins.example.com/core-structure/plugin.json',
  checksum: '6c2609b6d48480147dc33266e0c4ce46d4f467b5d4a8112a47b79c384015044e',
  installed: false,
  installedVersion: null,
  enabled: false,
};

const view: MarketplaceView = {
  catalogUrl: 'https://plugins.example.com/catalog.json',
  plugins: [
    { ...base, installed: true, installedVersion: '1.2.0', enabled: true },
    { ...base, id: 'session-digest', version: '0.3.1' },
  ],
};

describe('plugin action', () => {
  it('offers install for a plugin that is not installed', () => {
    expect(pluginAction(base)).toEqual({ label: 'Install', disabled: false });
  });

  it('offers an update when the installed version differs from the catalog', () => {
    expect(pluginAction({ ...base, installed: true, installedVersion: '1.1.0', enabled: true })).toEqual({
      label: 'Update to 1.2.0',
      disabled: false,
    });
  });

  it('shows installed and disabled when the installed version is the catalog version', () => {
    expect(pluginAction({ ...base, installed: true, installedVersion: '1.2.0', enabled: true })).toEqual({
      label: 'Installed',
      disabled: true,
    });
  });
});

describe('plugin status', () => {
  it('says whether a plugin is missing, on or off', () => {
    expect(pluginStatus(base)).toEqual({ label: 'Not installed', tone: 'none' });
    expect(pluginStatus({ ...base, installed: true, installedVersion: '1.2.0', enabled: true })).toEqual({
      label: 'On',
      tone: 'on',
    });
    expect(pluginStatus({ ...base, installed: true, installedVersion: '1.2.0', enabled: false })).toEqual({
      label: 'Off',
      tone: 'off',
    });
  });
});

describe('marketplace view', () => {
  it('explains an empty list: no catalog, or a catalog with no plugins', () => {
    expect(emptyReason({ catalogUrl: null, plugins: [] })).toContain('catalogUrl');
    expect(emptyReason({ catalogUrl: 'https://x.test/c.json', plugins: [] })).toBe('The catalog lists no plugins yet.');
    expect(emptyReason(view)).toBeNull();
  });

  it('names the catalog or says there is none', () => {
    expect(catalogLine(view)).toBe('Catalog: https://plugins.example.com/catalog.json');
    expect(catalogLine({ catalogUrl: null, plugins: [] })).toBe('This project names no catalog.');
  });

  it('replaces the row of an installed plugin without touching the others', () => {
    const installed = { ...base, installed: true, installedVersion: '1.2.0', enabled: true };
    const next = withInstalled(view, installed);
    expect(next.plugins[0]).toEqual(installed);
    expect(next.plugins[1]).toBe(view.plugins[1]);
    expect(view.plugins[0]?.installed).toBe(true);
  });

  it('toggles only an installed plugin and leaves the rest of the view as it was', () => {
    const off = withEnabled(view, 'core-structure', false);
    expect(off.plugins[0]?.enabled).toBe(false);
    expect(off.plugins[1]).toBe(view.plugins[1]);
    expect(withEnabled(view, 'session-digest', true).plugins[1]?.enabled).toBe(false);
  });
});
