import type {
  Tag,
  TagAssignment,
  TagConcept,
  TagDefinitions,
  TagKind,
  TagMode,
  TagRule,
  TagRuleSpec,
} from '@fluid-coding/contracts';
import { uniqueId } from './model';

// Edits of the working copy. Each returns a new TagDefinitions; none talks to the server.

const swap = <T>(items: readonly T[], from: number, to: number): T[] => {
  const next = [...items];
  const moved = next[from];
  const other = next[to];
  if (moved === undefined || other === undefined) return next;
  next[from] = other;
  next[to] = moved;
  return next;
};

export function addConcept(defs: TagDefinitions, name: string): { defs: TagDefinitions; id: string } {
  const id = uniqueId(name, (candidate) => defs.concepts.some((concept) => concept.id === candidate));
  const concept: TagConcept = {
    id,
    name: name.trim(),
    description: '',
    scope: ['crate', 'module'],
    mode: 'multi',
  };
  return { defs: { ...defs, concepts: [...defs.concepts, concept] }, id };
}

/** The "Crate" concept that generates one tag per workspace member. */
export function addCrateConcept(defs: TagDefinitions): { defs: TagDefinitions; id: string } {
  const created = addConcept(defs, 'Crate');
  const concepts = created.defs.concepts.map((concept) =>
    concept.id === created.id
      ? {
          ...concept,
          description: 'Which workspace member an entity belongs to.',
          mode: 'exclusive' as const,
          generator: { template: '{crate}' },
        }
      : concept,
  );
  return { defs: { ...created.defs, concepts }, id: created.id };
}

export function patchConcept(defs: TagDefinitions, id: string, patch: Partial<TagConcept>): TagDefinitions {
  return { ...defs, concepts: defs.concepts.map((c) => (c.id === id ? { ...c, ...patch } : c)) };
}

export function toggleScope(scope: readonly TagKind[], kind: TagKind, on: boolean): TagKind[] {
  const without = scope.filter((existing) => existing !== kind);
  return on ? [...without, kind] : without;
}

export function setMode(defs: TagDefinitions, id: string, mode: TagMode): TagDefinitions {
  return patchConcept(defs, id, { mode });
}

export function removeConcept(defs: TagDefinitions, id: string): TagDefinitions {
  const gone = new Set(defs.tags.filter((tag) => tag.conceptId === id).map((tag) => tag.id));
  return {
    ...defs,
    concepts: defs.concepts.filter((concept) => concept.id !== id),
    tags: defs.tags.filter((tag) => tag.conceptId !== id),
    assignments: defs.assignments.filter((a) => !gone.has(a.tagId) && !a.tagId.startsWith(`${id}:`)),
    exclusions: defs.exclusions.filter((a) => !gone.has(a.tagId) && !a.tagId.startsWith(`${id}:`)),
  };
}

export function addTag(defs: TagDefinitions, conceptId: string, name: string): { defs: TagDefinitions; id: string } {
  const id = uniqueId(name, (candidate) => defs.tags.some((tag) => tag.id === candidate));
  const position = defs.tags.length;
  const tag: Tag = {
    id,
    conceptId,
    name: name.trim(),
    color: `h${position % 10}`,
    pattern: position % 6,
    description: '',
    rules: [],
    generated: false,
  };
  return { defs: { ...defs, tags: [...defs.tags, tag] }, id };
}

export function patchTag(defs: TagDefinitions, id: string, patch: Partial<Tag>): TagDefinitions {
  return { ...defs, tags: defs.tags.map((tag) => (tag.id === id ? { ...tag, ...patch } : tag)) };
}

export function removeTag(defs: TagDefinitions, id: string): TagDefinitions {
  return {
    ...defs,
    tags: defs.tags.filter((tag) => tag.id !== id),
    assignments: defs.assignments.filter((a) => a.tagId !== id),
    exclusions: defs.exclusions.filter((a) => a.tagId !== id),
  };
}

function mapRules(defs: TagDefinitions, tagId: string, change: (rules: TagRule[]) => TagRule[]): TagDefinitions {
  return patchTag(defs, tagId, { rules: change(defs.tags.find((tag) => tag.id === tagId)?.rules ?? []) });
}

export function addRule(defs: TagDefinitions, tagId: string, spec: TagRuleSpec): { defs: TagDefinitions; id: string } {
  const used = new Set(defs.tags.flatMap((tag) => tag.rules.map((rule) => rule.id)));
  const id = uniqueId(`${tagId}-rule`, (candidate) => used.has(candidate));
  return { defs: mapRules(defs, tagId, (rules) => [...rules, { id, enabled: true, spec }]), id };
}

export function patchRule(
  defs: TagDefinitions,
  tagId: string,
  ruleId: string,
  patch: Partial<Pick<TagRule, 'enabled' | 'spec'>>,
): TagDefinitions {
  return mapRules(defs, tagId, (rules) => rules.map((rule) => (rule.id === ruleId ? { ...rule, ...patch } : rule)));
}

export function removeRule(defs: TagDefinitions, tagId: string, ruleId: string): TagDefinitions {
  return mapRules(defs, tagId, (rules) => rules.filter((rule) => rule.id !== ruleId));
}

/** Moves a rule one place; rules are evaluated in list order, so this changes which one wins. */
export function moveRule(defs: TagDefinitions, tagId: string, ruleId: string, direction: -1 | 1): TagDefinitions {
  return mapRules(defs, tagId, (rules) => {
    const from = rules.findIndex((rule) => rule.id === ruleId);
    const to = from + direction;
    return from < 0 || to < 0 || to >= rules.length ? rules : swap(rules, from, to);
  });
}

const same = (a: TagAssignment, b: TagAssignment) => a.tagId === b.tagId && a.entity === b.entity;

export function addAssignment(defs: TagDefinitions, item: TagAssignment, list: 'assignments' | 'exclusions'): TagDefinitions {
  return defs[list].some((existing) => same(existing, item)) ? defs : { ...defs, [list]: [...defs[list], item] };
}

export function removeAssignment(defs: TagDefinitions, item: TagAssignment, list: 'assignments' | 'exclusions'): TagDefinitions {
  return { ...defs, [list]: defs[list].filter((existing) => !same(existing, item)) };
}

/** Drops the manual assignments and exclusions on entities the Model no longer has. */
export function cleanOrphans(defs: TagDefinitions, orphans: readonly TagAssignment[]): TagDefinitions {
  const gone = (item: TagAssignment) => orphans.some((orphan) => same(orphan, item));
  return {
    ...defs,
    assignments: defs.assignments.filter((item) => !gone(item)),
    exclusions: defs.exclusions.filter((item) => !gone(item)),
  };
}

/** Keeps the working copy's provider switch in step with a switch the server already saved. */
export function withProvider(defs: TagDefinitions, id: string, enabled: boolean): TagDefinitions {
  return { ...defs, providers: [...defs.providers.filter((p) => p.id !== id), { id, enabled }] };
}
