import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { projectSettingsSchema } from './project';
import { findingVerificationSchema, verifyRequestSchema, verifyResponseSchema } from './verify';

// Shared with the Rust tests (crates/fluid-core/src/verification/tests.rs).
const fixture = JSON.parse(
  readFileSync(resolve(dirname(fileURLToPath(import.meta.url)), '../../../fixtures/contracts/verify.json'), 'utf8'),
) as { request: unknown; response: unknown; errored: unknown };

describe('finding verification contract', () => {
  it('parses the shared request, response and typed error', () => {
    expect(verifyRequestSchema.parse(fixture.request).findingIds).toEqual(['f-7c1d', 'f-9a02']);
    const response = verifyResponseSchema.parse(fixture.response);
    expect(response.results[0]?.state).toBe('verified');
    expect(findingVerificationSchema.parse(fixture.errored).error?.code).toBe('timeout');
  });

  it('refuses a command, a path or a budget in the request', () => {
    for (const key of ['testCommand', 'command', 'path', 'maxFindings']) {
      expect(verifyRequestSchema.safeParse({ ...(fixture.request as object), [key]: ['x'] }).success).toBe(false);
    }
  });

  it('rejects an unknown error code and a state that is not one of the three', () => {
    const errored = fixture.errored as { error: { code: string } };
    const bad = { ...errored, error: { ...errored.error, code: 'oops' } };
    expect(findingVerificationSchema.safeParse(bad).success).toBe(false);
    expect(findingVerificationSchema.safeParse({ ...errored, state: 'possible' }).success).toBe(false);
  });

  it('rejects a response whose attempted count or budget does not add up', () => {
    const response = structuredClone(fixture.response) as { attempted: number };
    response.attempted = 2;
    expect(verifyResponseSchema.safeParse(response).success).toBe(false);
  });

  it('reads the verification block of the project settings with its bounds', () => {
    const ok = projectSettingsSchema.parse({ verification: { testCommand: ['cargo', 'test'], maxFindings: 3 } });
    expect(ok.verification?.testCommand).toEqual(['cargo', 'test']);
    expect(projectSettingsSchema.safeParse({ verification: { maxFindings: 0 } }).success).toBe(false);
    expect(projectSettingsSchema.safeParse({ verification: { testCommand: [' '] } }).success).toBe(false);
  });
});
