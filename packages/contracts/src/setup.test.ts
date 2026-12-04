import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import {
  detectedWorkspaceSchema,
  setupApplyRequestSchema,
  setupApplyResultSchema,
  setupGuidedInputSchema,
  setupProposalSchema,
  setupRequestSchema,
  setupStatusSchema,
} from './setup';

const fixtureDir = resolve(dirname(fileURLToPath(import.meta.url)), '../../../fixtures/contracts');

interface SetupFixture {
  status: { detectedWorkspace?: unknown } & Record<string, unknown>;
  request: unknown;
  guided: unknown;
  proposal: Record<string, unknown>;
  apply: unknown;
  result: unknown;
}

const fixture = JSON.parse(readFileSync(resolve(fixtureDir, 'setup.json'), 'utf8')) as SetupFixture;
const pharo = JSON.parse(readFileSync(resolve(fixtureDir, 'pharo-setup.json'), 'utf8')) as {
  guided: unknown;
  proposal: Record<string, unknown>;
};

describe('setup wire contract', () => {
  it('parses the shared fixture', () => {
    const status = setupStatusSchema.parse(fixture.status);
    const proposal = setupProposalSchema.parse(fixture.proposal);
    const apply = setupApplyRequestSchema.parse(fixture.apply);
    const result = setupApplyResultSchema.parse(fixture.result);

    expect(status.needsSetup).toBe(true);
    expect(status.detectedWorkspace?.source).toBe('gitRoot');
    expect(status.detectedWorkspace?.repoPaths).toEqual(['.', 'apps/web']);
    expect(status.availablePlugins[0]?.id).toBe('ts-static');
    expect(proposal.repos[0]?.repoKey).toBe('fluid');
    expect(proposal.plugins[0]?.enabled).toBe(true);
    expect(apply.allowPermissions).toEqual([]);
    expect(result.launchPath).toBe('/');
  });

  it('accepts chat and guided requests and keeps their modes distinct', () => {
    const chat = setupRequestSchema.parse(fixture.request);
    const guided = setupRequestSchema.parse(fixture.guided);

    expect(chat.mode).toBe('chat');
    expect(guided.mode).toBe('guided');
    expect(setupRequestSchema.safeParse({ mode: 'chat', text: '' }).success).toBe(false);
    expect(setupRequestSchema.safeParse({ mode: 'voice', text: 'hello' }).success).toBe(false);
  });

  it('defaults guided fields to the safe task mode', () => {
    const parsed = setupGuidedInputSchema.parse({});
    expect(parsed.trust).toBe('task');
    expect(parsed.taskProvider).toBe('local');
    expect(parsed.repos).toEqual([]);
    expect(parsed.languages).toEqual([]);
    expect(parsed.kind).toBe('local');
  });

  it('round-trips the shared pharo setup without a local repo path', () => {
    const guided = setupGuidedInputSchema.parse(pharo.guided);
    expect(guided.kind).toBe('pharo');
    expect(guided.repos[0]?.path).toBeUndefined();
    expect(JSON.parse(JSON.stringify(guided))).toEqual(pharo.guided);

    const proposal = setupProposalSchema.parse(pharo.proposal);
    expect(proposal.kind).toBe('pharo');
    expect(proposal.taskProvider).toBe('github');
    expect(proposal.plugins).toEqual([]);
    expect(proposal.permissions).toEqual([]);
    expect(proposal.repos[0]?.remoteUrl).toBe('https://github.com/badetitou/Model.git');
    // Rust omits an empty permission list; zod defaults it.
    expect(JSON.parse(JSON.stringify(proposal))).toEqual({ ...pharo.proposal, permissions: [] });
  });

  it('rejects a pharo proposal whose repo has no remote URL', () => {
    expect(
      setupProposalSchema.safeParse({
        ...pharo.proposal,
        repos: [{ repoKey: 'model' }],
      }).success,
    ).toBe(false);
  });

  it('defaults detection to null and validates observed workspace facts', () => {
    const legacy = setupStatusSchema.parse({ needsSetup: true });
    expect(legacy.detectedWorkspace).toBeNull();
    const observed = fixture.status.detectedWorkspace as Record<string, unknown>;
    expect(detectedWorkspaceSchema.safeParse({ ...observed, source: 'magic' }).success).toBe(false);
  });

  it('rejects blank paths, unknown sources and empty repo lists', () => {
    expect(setupProposalSchema.safeParse({ ...fixture.proposal, source: 'oracle' }).success).toBe(false);
    expect(
      setupProposalSchema.safeParse({
        ...fixture.proposal,
        repos: [{ repoKey: 'fluid', path: '' }],
      }).success,
    ).toBe(false);
    expect(setupProposalSchema.safeParse({ ...fixture.proposal, repos: [] }).success).toBe(false);
    expect(
      setupStatusSchema.safeParse({
        needsSetup: true,
        availablePlugins: [{ id: 'x', kind: 'agent' }],
      }).success,
    ).toBe(false);
  });
});
