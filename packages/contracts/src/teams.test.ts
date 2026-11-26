import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { teamsDocumentSchema } from './teams';

const fixture = resolve(
  dirname(fileURLToPath(import.meta.url)),
  '../../../fixtures/contracts/teams.json',
);

describe('teams fixture', () => {
  it('parses a two-member team with optional fields', () => {
    const doc = teamsDocumentSchema.parse(JSON.parse(readFileSync(fixture, 'utf8')) as unknown);
    expect(doc.teams[0]?.members).toHaveLength(2);
    expect(doc.teams[0]?.members[1]?.model).toBeUndefined();
  });

  it('accepts the empty document', () => {
    expect(teamsDocumentSchema.parse({ teams: [] }).teams).toEqual([]);
  });

  it('rejects a member without a provider', () => {
    expect(
      teamsDocumentSchema.safeParse({
        teams: [{ id: 't', name: 'T', members: [{ id: 'a', role: 'dev' }] }],
      }).success,
    ).toBe(false);
  });
});
