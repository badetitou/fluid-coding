import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { pluginKindSchema, pluginRegistryViewSchema } from './index';

// Shared with the Rust test in `fluid-core` (`plugins/registry/tests.rs`).
const fixtureDir = resolve(dirname(fileURLToPath(import.meta.url)), '../../../fixtures/contracts');
const fixture = JSON.parse(readFileSync(resolve(fixtureDir, 'plugin-registry.json'), 'utf8')) as unknown;

describe('plugin registry contract', () => {
  it('parses the shared registry listing: six ports, bound and unbound plugins, refusals', () => {
    const view = pluginRegistryViewSchema.parse(fixture);
    expect(view.ports.map((port) => port.kind)).toEqual(pluginKindSchema.options);
    const analysis = view.ports.find((port) => port.kind === 'analysis');
    expect(analysis?.plugins.map((plugin) => [plugin.manifest.id, plugin.source, plugin.bound])).toEqual([
      ['structure', 'builtin', false],
      ['lint', 'installed', false],
    ]);
    expect(view.ports.find((port) => port.kind === 'agent')?.plugins[0]?.bound).toBe(true);
    expect(view.refused[0]?.code).toBe('runtimeNotAccepted');
  });

  it('knows exactly the six ports and refuses the removed kinds', () => {
    expect(pluginKindSchema.options).toEqual(['workspace', 'analysis', 'view', 'agent', 'forge', 'tools']);
    for (const kind of ['language', 'narrative', 'editor']) {
      expect(pluginKindSchema.safeParse(kind).success).toBe(false);
    }
  });
});
