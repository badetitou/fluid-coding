import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import {
  marketplaceErrorCodeSchema,
  marketplacePluginSchema,
  marketplaceViewSchema,
  perPluginSettingsSchema,
  pluginCatalogSchema,
  pluginToggleSchema,
} from './index';

// Shared with the Rust tests in `fluid-core` (`plugins/marketplace/tests.rs`).
const fixtureDir = resolve(dirname(fileURLToPath(import.meta.url)), '../../../fixtures/contracts');

function loadFixture(name: string): unknown {
  return JSON.parse(readFileSync(resolve(fixtureDir, name), 'utf8')) as unknown;
}

describe('plugin marketplace contract', () => {
  it('parses the shared catalog fixture', () => {
    const catalog = pluginCatalogSchema.parse(loadFixture('plugin-catalog.json'));
    expect(catalog.plugins.map((plugin) => plugin.id)).toEqual(['core-structure', 'session-digest']);
    expect(catalog.plugins[0]?.checksum).toHaveLength(64);
  });

  it('parses the shared marketplace view fixture with installed and enabled state', () => {
    const view = marketplaceViewSchema.parse(loadFixture('plugin-marketplace.json'));
    expect(view.catalogUrl).toBe('https://plugins.example.com/catalog.json');
    expect(view.plugins[0]).toMatchObject({ installed: true, enabled: true, installedVersion: '1.2.0' });
    expect(view.plugins[1]).toMatchObject({ installed: true, enabled: false });
    expect(view.plugins[2]).toMatchObject({ installed: false, installedVersion: null, enabled: false });
    expect(view.builtins.map((plugin) => plugin.id)).toEqual(['workspace:git', 'forge:github', 'forge:gitlab']);
    expect(view.builtins[0]).toMatchObject({ required: true, enabled: true });
    expect(view.builtins[2]).toMatchObject({ required: false, enabled: false });
    expect(view.pluginSettings.structure.showAllNodes).toBe(true);
  });

  it('parses per-plugin settings and defaults the Structure show-all switch off', () => {
    const settings = perPluginSettingsSchema.parse(loadFixture('plugin-settings.json'));
    expect(settings.structure.showAllNodes).toBe(true);
    expect(perPluginSettingsSchema.parse({}).structure.showAllNodes).toBe(false);
    expect(perPluginSettingsSchema.safeParse({ structure: { showAllNodes: 'yes' } }).success).toBe(false);
  });

  it('refuses a catalog it cannot trust: unknown format version, a bad checksum or a non-http source', () => {
    const catalog = loadFixture('plugin-catalog.json') as { plugins: Record<string, unknown>[] };
    const entry = catalog.plugins[0] ?? {};
    expect(pluginCatalogSchema.safeParse({ version: 2, plugins: [] }).success).toBe(false);
    expect(pluginCatalogSchema.safeParse({ version: 1, plugins: [{ ...entry, checksum: 'ABC' }] }).success).toBe(false);
    expect(pluginCatalogSchema.safeParse({ version: 1, plugins: [{ ...entry, source: 'file:///x' }] }).success).toBe(false);
    expect(pluginCatalogSchema.safeParse({ version: 1, plugins: [{ ...entry, id: '../x' }] }).success).toBe(false);
  });

  it('accepts an empty catalog and a project with no catalog URL', () => {
    expect(pluginCatalogSchema.parse({ version: 1, plugins: [] }).plugins).toEqual([]);
    const view = marketplaceViewSchema.parse({ catalogUrl: null, plugins: [] });
    expect(view.catalogUrl).toBeNull();
    expect(view.pluginSettings.structure.showAllNodes).toBe(false);
  });

  it('accepts an installed plugin and refuses a version that is not MAJOR.MINOR.PATCH', () => {
    const view = marketplaceViewSchema.parse(loadFixture('plugin-marketplace.json'));
    const installed = view.plugins[0];
    expect(marketplacePluginSchema.safeParse(installed).success).toBe(true);
    expect(marketplacePluginSchema.safeParse({ ...installed, installedVersion: 'latest' }).success).toBe(false);
  });

  it('parses the toggle response the server sends for enable and disable', () => {
    expect(pluginToggleSchema.parse({ id: 'core-structure', enabled: false })).toEqual({
      id: 'core-structure',
      enabled: false,
    });
    expect(pluginToggleSchema.safeParse({ id: 'Bad Id', enabled: true }).success).toBe(false);
  });

  it('knows every typed error code the server can send', () => {
    expect(marketplaceErrorCodeSchema.safeParse('checksumMismatch').success).toBe(true);
    expect(marketplaceErrorCodeSchema.safeParse('somethingElse').success).toBe(false);
  });
});
