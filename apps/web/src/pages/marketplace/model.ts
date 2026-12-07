import type { BuiltinPlugin, MarketplacePlugin, MarketplaceView } from '@fluid-coding/contracts';

export interface PluginAction {
  label: string;
  disabled: boolean;
}

/** The install button: install a missing plugin, update one to the catalog version, or nothing to do. */
export function pluginAction(plugin: MarketplacePlugin): PluginAction {
  if (!plugin.installed) return { label: 'Install', disabled: false };
  if (plugin.installedVersion !== plugin.version) return { label: `Update to ${plugin.version}`, disabled: false };
  return { label: 'Installed', disabled: true };
}

export interface PluginStatus {
  label: string;
  tone: 'on' | 'off' | 'none';
}

/** What the row says about the install: not installed, on, or installed and switched off. */
export function pluginStatus(plugin: MarketplacePlugin): PluginStatus {
  if (!plugin.installed) return { label: 'Not installed', tone: 'none' };
  return plugin.enabled ? { label: 'On', tone: 'on' } : { label: 'Off', tone: 'off' };
}

/** The line under the page title: where the catalog comes from, or that there is none. */
export function catalogLine(view: MarketplaceView): string {
  return view.catalogUrl ? `Catalog: ${view.catalogUrl}` : 'This project names no catalog.';
}

/** Why the list is empty, or null when there is something to show. */
export function emptyReason(view: MarketplaceView): string | null {
  if (!view.catalogUrl) return 'Add a catalogUrl to .fluid/plugins.json to browse plugins.';
  if (view.plugins.length === 0) return 'The catalog lists no plugins yet.';
  return null;
}

/** Replaces the row of one plugin with the server's answer after an install. */
export function withInstalled(view: MarketplaceView, installed: MarketplacePlugin): MarketplaceView {
  return {
    ...view,
    plugins: view.plugins.map((plugin) => (plugin.id === installed.id ? installed : plugin)),
  };
}

/** Sets the enabled flag of one installed plugin or built-in; a plugin that is not installed stays
 *  off, and a required built-in stays on. */
export function withEnabled(view: MarketplaceView, id: string, enabled: boolean): MarketplaceView {
  return {
    ...view,
    plugins: view.plugins.map((plugin) =>
      plugin.id === id && plugin.installed ? { ...plugin, enabled } : plugin,
    ),
    builtins: view.builtins.map((plugin) =>
      plugin.id === id && !plugin.required ? { ...plugin, enabled } : plugin,
    ),
  };
}

const KIND_TITLES: Record<BuiltinPlugin['kind'], string> = {
  workspace: 'Workspace',
  analysis: 'Analyses',
  view: 'Review tabs',
  agent: 'Agents',
  forge: 'Forges',
  tools: 'Tool servers',
};

export interface BuiltinGroup {
  kind: BuiltinPlugin['kind'];
  title: string;
  plugins: BuiltinPlugin[];
}

/** The built-ins grouped by port, in the order of `KIND_TITLES`; a port with none is left out. */
export function builtinGroups(builtins: BuiltinPlugin[]): BuiltinGroup[] {
  return (Object.keys(KIND_TITLES) as BuiltinPlugin['kind'][])
    .map((kind) => ({ kind, title: KIND_TITLES[kind], plugins: builtins.filter((plugin) => plugin.kind === kind) }))
    .filter((group) => group.plugins.length > 0);
}
