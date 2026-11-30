import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import {
  teamsAssistantReplySchema,
  teamsAssistantRequestSchema,
  teamsDocumentSchema,
} from './teams';

const read = (name: string): unknown =>
  JSON.parse(
    readFileSync(
      resolve(dirname(fileURLToPath(import.meta.url)), `../../../fixtures/contracts/${name}`),
      'utf8',
    ),
  );

describe('teams assistant fixtures', () => {
  it('parses the request and the reply with a proposal', () => {
    const request = teamsAssistantRequestSchema.parse(read('teams-assistant-request.json'));
    expect(request.messages[0]?.role).toBe('user');
    const reply = teamsAssistantReplySchema.parse(read('teams-assistant-reply.json'));
    expect(reply.proposal?.teams[0]?.members).toHaveLength(2);
  });

  it('accepts a plain reply and rejects a missing proposal field', () => {
    expect(teamsAssistantReplySchema.parse({ reply: 'Which roles?', proposal: null }).proposal).toBe(
      null,
    );
    expect(teamsAssistantReplySchema.safeParse({ reply: 'x' }).success).toBe(false);
  });

  it('rejects an unknown message role', () => {
    expect(
      teamsAssistantRequestSchema.safeParse({
        messages: [{ role: 'system', content: 'x' }],
        teams: { teams: [] },
      }).success,
    ).toBe(false);
  });
});

const fixture = resolve(
  dirname(fileURLToPath(import.meta.url)),
  '../../../fixtures/contracts/teams.json',
);

describe('teams fixture', () => {
  it('parses a two-member team with optional fields', () => {
    const doc = teamsDocumentSchema.parse(JSON.parse(readFileSync(fixture, 'utf8')) as unknown);
    expect(doc.teams[0]?.members).toHaveLength(2);
    expect(doc.teams[0]?.members[1]?.model).toBeUndefined();
    expect(doc.teams[0]?.lead).toBe('reviewer');
  });

  it('leaves the lead absent when the file has none', () => {
    const doc = teamsDocumentSchema.parse({
      teams: [{ id: 't', name: 'T', members: [{ id: 'a', role: 'dev', providerId: 'opencode' }] }],
    });
    expect(doc.teams[0]?.lead).toBeUndefined();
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
