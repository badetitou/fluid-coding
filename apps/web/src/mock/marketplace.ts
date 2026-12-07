import type { MarketplaceView } from '@fluid-coding/contracts';

/** Mock-mode stand-in for `GET /api/plugins/marketplace`: a small catalog with one plugin installed. */
export const mockMarketplace: MarketplaceView = {
  catalogUrl: 'https://plugins.example.com/catalog.json',
  pluginSettings: { structure: { showAllNodes: false } },
  plugins: [
    {
      id: 'core-structure',
      version: '1.2.0',
      description: 'Structure tab with the core package’s architecture rules.',
      source: 'https://plugins.example.com/core-structure/1.2.0/plugin.json',
      checksum: '6c2609b6d48480147dc33266e0c4ce46d4f467b5d4a8112a47b79c384015044e',
      installed: true,
      installedVersion: '1.2.0',
      enabled: true,
    },
    {
      id: 'session-digest',
      version: '0.3.1',
      description: 'Session analysis summary for each reviewed task.',
      source: 'https://plugins.example.com/session-digest/0.3.1/plugin.json',
      checksum: '2a35ac92592545aba95a55bc551f1edc8eb735c2c6e8176fb805f5f57a29c2ed',
      installed: false,
      installedVersion: null,
      enabled: false,
    },
  ],
  builtins: [
    { id: 'workspace:git', label: 'Git workspace', kind: 'workspace', version: '1.0.0', enabled: true, required: true },
    { id: 'forge:github', label: 'GitHub', kind: 'forge', version: '1.0.0', enabled: true, required: false },
    { id: 'forge:gitlab', label: 'GitLab', kind: 'forge', version: '1.0.0', enabled: true, required: false },
    { id: 'model', label: 'Model', kind: 'analysis', version: '1.0.0', enabled: true, required: false },
  ],
};
