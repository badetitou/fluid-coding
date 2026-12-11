import {
  marketplacePluginSchema,
  marketplaceViewSchema,
  perPluginSettingsSchema,
  pluginToggleSchema,
  type MarketplacePlugin,
  type MarketplaceView,
  type PerPluginSettings,
  type PluginToggle,
} from '@fluid-coding/contracts';
import { mockMarketplace } from '../mock/marketplace';
import { apiMode, getJson, sendJson } from './client';

// Mock mode keeps its own copy so install and toggle still show a change under `pnpm dev`.
let mockView: MarketplaceView = structuredClone(mockMarketplace);

function mockPlugin(id: string): MarketplacePlugin {
  const plugin = mockView.plugins.find((item) => item.id === id);
  if (!plugin) throw new Error(`plugin \`${id}\` is not in the catalog`);
  return plugin;
}

/** The project's catalog merged with its install and enable state. */
export function marketplaceView(): Promise<MarketplaceView> {
  if (apiMode === 'mock') return Promise.resolve(structuredClone(mockView));
  return getJson<unknown>('/plugins/marketplace').then((value) => marketplaceViewSchema.parse(value));
}

/** Installs the catalog version of a plugin; the server verifies its checksum before writing. */
export function installPlugin(id: string): Promise<MarketplacePlugin> {
  if (apiMode === 'mock') {
    const plugin = mockPlugin(id);
    plugin.installed = true;
    plugin.installedVersion = plugin.version;
    plugin.enabled = true;
    return Promise.resolve({ ...plugin });
  }
  return sendJson<unknown>(`/plugins/${encodeURIComponent(id)}/install`, 'POST', {}).then((value) =>
    marketplacePluginSchema.parse(value),
  );
}

/** Turns an installed plugin or a built-in on or off. It does not need the catalog to be reachable. */
export function setPluginEnabled(id: string, enabled: boolean): Promise<PluginToggle> {
  if (apiMode === 'mock') {
    const builtin = mockView.builtins.find((item) => item.id === id);
    if (builtin) {
      if (builtin.required) return Promise.reject(new Error(`\`${id}\` is required and cannot be switched off`));
      builtin.enabled = enabled;
      return Promise.resolve({ id, enabled });
    }
    mockPlugin(id).enabled = enabled;
    return Promise.resolve({ id, enabled });
  }
  const action = enabled ? 'enable' : 'disable';
  return sendJson<unknown>(`/plugins/${encodeURIComponent(id)}/${action}`, 'POST', {}).then((value) =>
    pluginToggleSchema.parse(value),
  );
}

/** The per-plugin options this project persists in `.fluid/plugins.json`. */
export function pluginSettings(): Promise<PerPluginSettings> {
  if (apiMode === 'mock') return Promise.resolve(structuredClone(mockView.pluginSettings));
  return getJson<unknown>('/plugins/settings').then((value) => perPluginSettingsSchema.parse(value));
}

/** Replaces the per-plugin options; the server keeps the rest of `.fluid/plugins.json` as it was. */
export function savePluginSettings(settings: PerPluginSettings): Promise<PerPluginSettings> {
  if (apiMode === 'mock') {
    mockView.pluginSettings = structuredClone(settings);
    return Promise.resolve(structuredClone(settings));
  }
  return sendJson<unknown>('/plugins/settings', 'PUT', settings).then((value) =>
    perPluginSettingsSchema.parse(value),
  );
}
