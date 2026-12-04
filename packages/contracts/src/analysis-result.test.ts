import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { pluginResultSchema } from './index';

// Shared with the Rust tests in `fluid-server` (`process_plugin/tests/contract_tests.rs`).
const fixtureDir = resolve(dirname(fileURLToPath(import.meta.url)), '../../../fixtures/contracts');
const fixture = JSON.parse(readFileSync(resolve(fixtureDir, 'process-plugin.json'), 'utf8')) as {
  protocolVersion: number;
  analysis: { run: { response: { result: unknown } } };
};

describe('process plugin analysis result', () => {
  it('parses the answer of analysis/run as the route serves it', () => {
    const result = pluginResultSchema.parse(fixture.analysis.run.response.result);
    expect(result.state).toBe('ready');
    expect(result.data).toMatchObject({ result: 'refstats.report', entities: 2 });
    expect(fixture.protocolVersion).toBe(1);
  });

  it('refuses a state the kernel does not know', () => {
    expect(pluginResultSchema.safeParse({ state: 'done', data: null }).success).toBe(false);
  });
});
