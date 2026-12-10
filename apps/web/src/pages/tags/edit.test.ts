import { describe, expect, it } from 'vitest';
import type { TagDefinitions } from '@fluid-coding/contracts';
import {
  addAssignment,
  addConcept,
  addCrateConcept,
  addRule,
  addTag,
  cleanOrphans,
  moveRule,
  patchConcept,
  patchRule,
  removeAssignment,
  removeConcept,
  removeRule,
  removeTag,
  toggleScope,
  withProvider,
} from './edit';

const empty: TagDefinitions = { version: 1, concepts: [], tags: [], assignments: [], exclusions: [], providers: [] };

function seeded() {
  const concept = addConcept(empty, 'Layer');
  const tag = addTag(concept.defs, concept.id, 'Domain');
  const first = addRule(tag.defs, tag.id, { type: 'crate', pattern: 'core' });
  const second = addRule(first.defs, tag.id, { type: 'name', pattern: '^x' });
  return { defs: second.defs, concept: concept.id, tag: tag.id, rules: [first.id, second.id] };
}

describe('concepts and tags', () => {
  it('creates a concept with a valid unique id and sensible defaults', () => {
    const first = addConcept(empty, 'Review focus');
    const second = addConcept(first.defs, 'Review focus');
    expect(first.id).toBe('review-focus');
    expect(second.id).toBe('review-focus-2');
    expect(first.defs.concepts[0]).toMatchObject({ mode: 'multi', scope: ['crate', 'module'] });
  });

  it('builds the crate template as an exclusive generator concept', () => {
    const { defs, id } = addCrateConcept(empty);
    expect(defs.concepts.find((c) => c.id === id)).toMatchObject({ mode: 'exclusive', generator: { template: '{crate}' } });
  });

  it('gives each new tag its own hue and pattern', () => {
    const { defs, concept } = seeded();
    const next = addTag(defs, concept, 'Other');
    const [a, b] = next.defs.tags;
    expect([a?.color, b?.color]).toEqual(['h0', 'h1']);
    expect([a?.pattern, b?.pattern]).toEqual([0, 1]);
  });

  it('adds and removes scope kinds without duplicates', () => {
    expect(toggleScope(['crate'], 'module', true)).toEqual(['crate', 'module']);
    expect(toggleScope(['crate', 'module'], 'crate', false)).toEqual(['module']);
    expect(toggleScope(['crate'], 'crate', true)).toEqual(['crate']);
  });

  it('deleting a concept or a tag takes its rules, assignments and exclusions with it', () => {
    const { defs, concept, tag } = seeded();
    const marked = addAssignment(addAssignment(defs, { tagId: tag, entity: 'e' }, 'assignments'), { tagId: tag, entity: 'x' }, 'exclusions');
    expect(removeTag(marked, tag)).toMatchObject({ tags: [], assignments: [], exclusions: [] });
    expect(removeConcept(marked, concept)).toMatchObject({ concepts: [], tags: [], assignments: [], exclusions: [] });
  });

  it('renames a concept', () => {
    const { defs, concept } = seeded();
    expect(patchConcept(defs, concept, { name: 'Tier' }).concepts[0]?.name).toBe('Tier');
  });
});

describe('rules', () => {
  it('keeps list order, which decides which rule wins', () => {
    const { defs, tag, rules } = seeded();
    const ids = (d: TagDefinitions) => d.tags[0]?.rules.map((r) => r.id);
    expect(ids(defs)).toEqual(rules);
    expect(ids(moveRule(defs, tag, rules[1] ?? '', -1))).toEqual([rules[1], rules[0]]);
    expect(ids(moveRule(defs, tag, rules[0] ?? '', -1))).toEqual(rules);
    expect(ids(moveRule(defs, tag, rules[1] ?? '', 1))).toEqual(rules);
  });

  it('edits and deletes one rule', () => {
    const { defs, tag, rules } = seeded();
    const off = patchRule(defs, tag, rules[0] ?? '', { enabled: false });
    expect(off.tags[0]?.rules[0]?.enabled).toBe(false);
    expect(removeRule(off, tag, rules[0] ?? '').tags[0]?.rules).toHaveLength(1);
  });
});

describe('assignments', () => {
  it('does not add the same assignment twice and removes one by tag and entity', () => {
    const item = { tagId: 't', entity: 'e' };
    const once = addAssignment(empty, item, 'assignments');
    expect(addAssignment(once, item, 'assignments').assignments).toHaveLength(1);
    expect(removeAssignment(once, item, 'assignments').assignments).toEqual([]);
  });

  it('cleans only the orphans it is given', () => {
    let defs = addAssignment(empty, { tagId: 't', entity: 'gone' }, 'assignments');
    defs = addAssignment(defs, { tagId: 't', entity: 'here' }, 'assignments');
    defs = addAssignment(defs, { tagId: 't', entity: 'gone' }, 'exclusions');
    const clean = cleanOrphans(defs, [{ tagId: 't', entity: 'gone' }]);
    expect(clean.assignments.map((a) => a.entity)).toEqual(['here']);
    expect(clean.exclusions).toEqual([]);
  });
});

describe('providers', () => {
  it('replaces the switch of one provider', () => {
    const once = withProvider(empty, 'p', false);
    expect(withProvider(once, 'p', true).providers).toEqual([{ id: 'p', enabled: true }]);
  });
});
