import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { inspectResponseSchema } from './inspect';

// Shared with the Rust test in fluid-core (inspect_view.rs).
const fixture = resolve(
  dirname(fileURLToPath(import.meta.url)),
  '../../../fixtures/contracts/inspect.json',
);

describe('inspect fixture', () => {
  const response = inspectResponseSchema.parse(JSON.parse(readFileSync(fixture, 'utf8')));

  it('parses the header and the three section states', () => {
    expect(response.header.container).toEqual(['fluid_core', 'sessions']);
    expect(response.sections.map((section) => section.state)).toEqual([
      'ready',
      'failed',
      'unsupported',
    ]);
  });

  it('carries a typed problem on a section that is not ready', () => {
    expect(response.sections[1]?.problem?.code).toBe('structure_failed');
  });

  it('rejects an unknown section state', () => {
    const bad = { ...response, sections: [{ ...response.sections[0], state: 'running' }] };
    expect(inspectResponseSchema.safeParse(bad).success).toBe(false);
  });
});
