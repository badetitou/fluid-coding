import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import {
  rulePreviewSchema,
  tagCatalogSchema,
  tagInvalidSchema,
  tagReportSchema,
  tagResolveResponseSchema,
  tagRuleSpecSchema,
} from './tags';

// Shared with the Rust tests (crates/fluid-core/src/tags/tests_wire.rs).
const fixture = JSON.parse(
  readFileSync(
    resolve(dirname(fileURLToPath(import.meta.url)), '../../../fixtures/contracts/tags.json'),
    'utf8',
  ),
) as Record<string, unknown>;

describe('tags contract', () => {
  it('parses the catalog with generated, provided and failed-provider entries', () => {
    const catalog = tagCatalogSchema.parse(fixture.catalog);
    expect(catalog.generatedTags[0]?.generated).toBe(true);
    expect(catalog.providedTags[0]?.source).toBe('plugin.analysis');
    expect(catalog.providers[0]?.state).toBe('failed');
    expect(catalog.definitions.tags[0]?.rules.map((rule) => rule.spec.type)).toEqual([
      'crate',
      'path',
      'name',
      'kind',
      'relation',
    ]);
  });

  it('parses a resolve answer with every origin shape', () => {
    const answer = tagResolveResponseSchema.parse(fixture.resolve);
    expect(answer.tags['model-core/graph']?.map((ref) => ref.origin)).toEqual(['own', 'inherited']);
  });

  it('parses a preview, a preview error, the report and a refused save', () => {
    expect(rulePreviewSchema.parse(fixture.preview).warning).toMatch(/no workspace member/i);
    expect(rulePreviewSchema.parse(fixture.previewError).error?.code).toBe('invalid_regex');
    expect(tagReportSchema.parse(fixture.report).orphans).toHaveLength(1);
    expect(tagInvalidSchema.parse(fixture.invalid).code).toBe('tags_invalid');
  });

  it('refuses an unknown rule type', () => {
    expect(tagRuleSpecSchema.safeParse({ type: 'regexp', pattern: 'x' }).success).toBe(false);
  });
});
