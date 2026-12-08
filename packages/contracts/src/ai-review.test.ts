import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import {
  aiReviewSettingsSchema,
  onDemandIdleSchema,
  pluginFindingsSchema,
  pluginResultSchema,
  projectSettingsSchema,
  reviewTabSchema,
} from './index';

// Shared with the Rust test in `fluid-core` (`ai_review/fixture_tests.rs`).
const fixtureDir = resolve(dirname(fileURLToPath(import.meta.url)), '../../../fixtures/contracts');
const read = (name: string) => JSON.parse(readFileSync(resolve(fixtureDir, name), 'utf8')) as Record<string, any>;
const fixture = read('ai-review.json');
const views = read('plugin-result-views.json') as { cases: { name: string; data: unknown }[] };

describe('on-demand analysis states', () => {
  it('parse idle, idle without an agent, and running with the idle shape as data', () => {
    for (const name of ['idle', 'idleWithoutAgent', 'running']) {
      const result = pluginResultSchema.parse(fixture[name]);
      expect(['idle', 'running']).toContain(result.state);
      expect(onDemandIdleSchema.safeParse(result.data).success, name).toBe(true);
    }
    expect(onDemandIdleSchema.parse(fixture['idle'].data).notice).toBe('This sends the diff of the changed files (secret-looking files are left out) to Claude Code. The agent runs in an empty directory with a reduced environment, but its own tools can still read files you can read and your own agent allow-rules apply.');
    expect(onDemandIdleSchema.parse(fixture['idleWithoutAgent'].data).agent).toBeNull();
  });

  it('parse every typed failure as a failed result with its code', () => {
    const codes = fixture['failures'].map((failure: { code: string }) => failure.code);
    expect(codes).toEqual(['agent_unavailable', 'timeout', 'no_changes', 'unparseable_answer', 'budget_exceeded', 'canceled', 'agent_not_confinable']);
    for (const data of fixture['failures']) expect(pluginResultSchema.parse({ state: 'failed', data }).state).toBe('failed');
  });

  it('refuse an unknown state', () => {
    expect(pluginResultSchema.safeParse({ state: 'paused', data: null }).success).toBe(false);
  });
});

describe('AI review findings and tab', () => {
  it('accept the answer with its dropped counts and refuse a negative one', () => {
    const answer = views.cases.find((item) => item.name === 'findings from the AI review with dropped counts')?.data;
    expect(pluginFindingsSchema.parse(answer).dropped).toEqual({ ungrounded: 4, unknownRule: 2, duplicates: 1, malformed: 0 });
    const negative = views.cases.find((item) => item.name === 'findings with a negative dropped count')?.data;
    expect(pluginFindingsSchema.safeParse(negative).success).toBe(false);
  });

  it('mark an on-demand tab and default everything else to not on demand', () => {
    const tab = { id: 'ai-review-findings', title: 'AI review', version: '0.0.0', source: 'builtin', bound: true };
    expect(reviewTabSchema.parse({ ...tab, onDemand: true }).onDemand).toBe(true);
    expect(reviewTabSchema.parse(tab).onDemand).toBeUndefined();
  });
});

describe('aiReview project settings', () => {
  it('accept the valid blocks and refuse the out-of-range ones', () => {
    for (const valid of fixture['settings'].valid) expect(aiReviewSettingsSchema.safeParse(valid).success, JSON.stringify(valid)).toBe(true);
    for (const invalid of fixture['settings'].invalid) expect(aiReviewSettingsSchema.safeParse(invalid).success, JSON.stringify(invalid)).toBe(false);
  });

  it('sit beside verification in the project settings and stay optional', () => {
    expect(projectSettingsSchema.parse({ aiReview: { maxFiles: 5 } }).aiReview).toEqual({ maxFiles: 5 });
    expect(projectSettingsSchema.parse({}).aiReview).toBeUndefined();
  });
});
