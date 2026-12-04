import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { modelAnalysisSchema, modelStatusSchema } from './model';

// Shared with the Rust tests in fluid-core (model_view.rs).
const fixtureDir = resolve(dirname(fileURLToPath(import.meta.url)), '../../../fixtures/contracts');
const load = (name: string): unknown =>
  JSON.parse(readFileSync(resolve(fixtureDir, name), 'utf8')) as unknown;

describe('model fixtures', () => {
  it('parses the status the Rust contract emits', () => {
    const status = modelStatusSchema.parse(load('model-status.json'));
    expect(status.state).toBe('ready');
    expect(status.languages).toContain('rust');
  });

  it('parses the analysis the Rust contract emits', () => {
    const analysis = modelAnalysisSchema.parse(load('model-analysis.json'));
    expect(analysis.cycles.components[0]).toHaveLength(2);
    expect(analysis.unused.total).toBe(40);
    expect(analysis.cycles.selfLoopCount).toBe(3);
  });

  it('rejects an unknown state', () => {
    expect(modelStatusSchema.safeParse({ state: 'maybe' }).success).toBe(false);
  });
});
