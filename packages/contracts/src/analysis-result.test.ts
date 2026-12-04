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

  it('parses the failed shape the kernel serves when the Model is not usable', () => {
    const result = pluginResultSchema.parse({
      state: 'failed',
      data: { code: 'no_project', message: 'no project is open' },
    });
    expect(result.state).toBe('failed');
    expect(result.data).toEqual({ code: 'no_project', message: 'no project is open' });
  });

  it('parses the not-ready shape: indexing with no data', () => {
    expect(pluginResultSchema.parse({ state: 'indexing', data: null })).toEqual({
      state: 'indexing',
      data: null,
    });
  });

  it('expects data on the wire: the server turns a plugin answer without data into null', () => {
    // The Rust side reads a missing `data` as null (fluid-core test), so the route always sends it.
    expect(pluginResultSchema.safeParse({ state: 'unsupported' }).success).toBe(false);
    expect(pluginResultSchema.parse({ state: 'unsupported', data: null }).data).toBeNull();
  });

  it('refuses a state the kernel does not know', () => {
    expect(pluginResultSchema.safeParse({ state: 'done', data: null }).success).toBe(false);
  });
});
