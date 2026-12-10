import { describe, expect, it } from 'vitest';
import type { Tag, TagCatalog, TagDefinitions } from '@fluid-coding/contracts';
import {
  COLOR_CHOICES,
  computedAgo,
  conceptViews,
  errorsBySubject,
  isDirty,
  patternName,
  providerPill,
  ruleIsBlank,
  ruleOfType,
  ruleText,
  tagColor,
  tagSource,
  uniqueId,
} from './model';

const tag = (id: string, conceptId: string, extra: Partial<Tag> = {}): Tag => ({
  id,
  conceptId,
  name: id,
  color: 'domain',
  pattern: 0,
  description: '',
  rules: [],
  generated: false,
  ...extra,
});

const draft: TagDefinitions = {
  version: 1,
  concepts: [
    { id: 'layer', name: 'Layer', description: '', scope: ['crate'], mode: 'exclusive' },
    { id: 'crate', name: 'Crate', description: '', scope: ['crate'], mode: 'exclusive', generator: { template: '{crate}' } },
  ],
  tags: [tag('domain', 'layer')],
  assignments: [],
  exclusions: [],
  providers: [],
};

const catalog: TagCatalog = {
  definitions: draft,
  generatedTags: [tag('crate:core', 'crate', { generated: true })],
  providedConcepts: [{ id: 'p:hot', name: 'Hot', description: '', scope: ['function'], mode: 'multi', source: 'p' }],
  providedTags: [tag('p:hot/churn', 'p:hot', { source: 'p' })],
  providers: [],
  consumers: [],
  crates: ['core'],
};

describe('conceptViews', () => {
  it('lists own concepts with generated tags first, then provider concepts as read-only', () => {
    const views = conceptViews(draft, catalog);
    expect(views.map((view) => [view.concept.id, view.provided, view.tags.map((t) => t.id)])).toEqual([
      ['layer', false, ['domain']],
      ['crate', false, ['crate:core']],
      ['p:hot', true, ['p:hot/churn']],
    ]);
  });
});

describe('tag display', () => {
  it('names where a tag comes from', () => {
    expect(tagSource(tag('a', 'c', { source: 'p' }))).toBe('plugin');
    expect(tagSource(tag('a', 'c', { generated: true }))).toBe('generated');
    expect(tagSource(tag('a', 'c', { rules: [{ id: 'r', enabled: true, spec: { type: 'kind', kind: 'type' } }] }))).toBe('auto');
    expect(tagSource(tag('a', 'c'))).toBe('manual');
  });

  it('maps colour and pattern to tokens and names, with a safe fallback', () => {
    expect(tagColor({ color: 'h3' })).toBe('var(--tag-h3)');
    expect(COLOR_CHOICES).toHaveLength(16);
    expect(patternName(2)).toBe('Dots');
    expect(patternName(99)).toBe('Solid');
  });

  it('writes every rule kind as one line', () => {
    expect(ruleText({ type: 'crate', pattern: 'model-*' })).toBe('crate = model-*');
    expect(ruleText({ type: 'path', pattern: 'a/**' })).toBe('path ~ a/**');
    expect(ruleText({ type: 'name', pattern: '^x' })).toBe('name ~ /^x/');
    expect(ruleText({ type: 'kind', kind: 'type' })).toBe('kind = type');
    expect(ruleText({ type: 'relation', relation: 'calledBy', target: 'cli' })).toBe('is called by cli');
  });
});

describe('rules', () => {
  it('keeps the typed value when the type changes and starts a kind rule on function', () => {
    const typed = { type: 'path', pattern: 'crates/**' } as const;
    expect(ruleOfType('name', typed)).toEqual({ type: 'name', pattern: 'crates/**' });
    expect(ruleOfType('relation', typed)).toEqual({ type: 'relation', relation: 'dependsOn', target: 'crates/**' });
    expect(ruleOfType('kind', typed)).toEqual({ type: 'kind', kind: 'function' });
  });

  it('knows a blank rule before the server is asked', () => {
    expect(ruleIsBlank({ type: 'name', pattern: ' ' })).toBe(true);
    expect(ruleIsBlank({ type: 'relation', relation: 'dependsOn', target: '' })).toBe(true);
    expect(ruleIsBlank({ type: 'kind', kind: 'type' })).toBe(false);
    expect(ruleIsBlank({ type: 'crate', pattern: 'core' })).toBe(false);
  });
});

describe('working copy', () => {
  it('is dirty only when it differs from the saved definitions', () => {
    expect(isDirty(draft, structuredClone(draft))).toBe(false);
    expect(isDirty({ ...draft, tags: [] }, draft)).toBe(true);
  });

  it('groups server problems by the rule or tag they name', () => {
    const grouped = errorsBySubject([
      { code: 'invalid_regex', message: 'a', subject: 'r1' },
      { code: 'invalid_glob', message: 'b', subject: 'r1' },
      { code: 'empty_name', message: 'c' },
    ]);
    expect(grouped.get('r1')?.map((e) => e.message)).toEqual(['a', 'b']);
    expect(grouped.get('')?.length).toBe(1);
  });

  it('derives unique ids the server accepts', () => {
    expect(uniqueId('High churn!', () => false)).toBe('high-churn');
    expect(uniqueId('***', () => false)).toBe('tag');
    expect(uniqueId('A', (id) => id === 'a' || id === 'a-2')).toBe('a-3');
  });
});

describe('providers', () => {
  const status = { id: 'p', label: 'P', enabled: true, computedAt: null, error: null, entityCount: 0 } as const;

  it('says what each state means', () => {
    expect(providerPill({ ...status, state: 'failed' })).toEqual({ label: 'Failed, tags are stale', tone: 'bad' });
    expect(providerPill({ ...status, state: 'ok' }).tone).toBe('ok');
    expect(providerPill({ ...status, state: 'disabled' }).tone).toBe('off');
    expect(providerPill({ ...status, state: 'idle' }).tone).toBe('mid');
  });

  it('words the age of a run', () => {
    expect(computedAgo(null, 100)).toBe('never');
    expect(computedAgo(100, 130)).toBe('just now');
    expect(computedAgo(0, 61)).toBe('1 minute ago');
    expect(computedAgo(0, 4 * 3600)).toBe('4 hours ago');
    expect(computedAgo(0, 3 * 86_400)).toBe('3 days ago');
  });
});
