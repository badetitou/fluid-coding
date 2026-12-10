import { describe, expect, it } from 'vitest';
import type { Tag, TagCatalog, TagRef } from '@fluid-coding/contracts';
import {
  badgeSegments,
  buildRequest,
  changeChip,
  childrenOf,
  edgeWidth,
  legendOf,
  lookOf,
  looksOf,
  mapSummary,
  nodeLabel,
  reconcileSelection,
  stateOf,
  slicePath,
  stepKey,
  tagPatternId,
  tagColor,
  tagLabel,
  tagStyle,
  tagsSummary,
  toggled,
  truncate,
  withLabels,
  type MapData,
  type MapNode,
} from './model';

const tag = (tagId: string, origin: TagRef['origin'] = 'own'): TagRef => ({
  tagId,
  conceptId: tagId.split(':')[0] ?? tagId,
  origin,
});
const node = (key: string, extra: Partial<MapNode> = {}): MapNode => ({
  key,
  name: key,
  kind: 'module',
  tags: [],
  expandable: false,
  changed: false,
  changedCount: 0,
  size: 1,
  ...extra,
});

describe('buildRequest', () => {
  it('asks for the default seed with no root, and sorts the expanded keys', () => {
    expect(buildRequest('all', 'containment', new Set(['b', 'a']), [])).toEqual({
      roots: [],
      expanded: ['a', 'b'],
      mode: 'containment',
    });
  });

  it('seeds from the changed roots the server reported', () => {
    expect(buildRequest('changed', 'tag', new Set(), ['crate:a'])?.roots).toEqual(['crate:a']);
  });

  it('makes no request for no seed, nor for a changed seed with nothing changed', () => {
    expect(buildRequest('none', 'containment', new Set(), [])).toBeNull();
    expect(buildRequest('changed', 'containment', new Set(), [])).toBeNull();
  });
});

describe('selection and navigation', () => {
  const before = [
    node('crate'),
    node('mod', { parent: 'crate' }),
    node('fn', { parent: 'mod' }),
  ];

  it('keeps a selection that is still drawn', () => {
    expect(reconcileSelection('fn', before, before)).toBe('fn');
  });

  it('moves a hidden selection to its nearest drawn container', () => {
    expect(reconcileSelection('fn', before, before.slice(0, 2))).toBe('mod');
    expect(reconcileSelection('fn', before, before.slice(0, 1))).toBe('crate');
  });

  it('drops a selection that has no drawn container', () => {
    expect(reconcileSelection('fn', before, [node('other')])).toBeNull();
    expect(reconcileSelection(null, before, before)).toBeNull();
  });

  it('steps through keys with wrap-around, starting at either end', () => {
    const keys = ['a', 'b', 'c'];
    expect(stepKey(keys, 'a', 1)).toBe('b');
    expect(stepKey(keys, 'a', -1)).toBe('c');
    expect(stepKey(keys, 'c', 1)).toBe('a');
    expect(stepKey(keys, null, 1)).toBe('a');
    expect(stepKey(keys, null, -1)).toBe('c');
    expect(stepKey([], null, 1)).toBeNull();
  });

  it('groups children under their parent, roots under the empty key', () => {
    const groups = childrenOf(before);
    expect(groups.get('')?.map((n) => n.key)).toEqual(['crate']);
    expect(groups.get('mod')?.map((n) => n.key)).toEqual(['fn']);
  });

  it('toggles a key without touching the original set', () => {
    const original = new Set(['a']);
    expect([...toggled(original, 'b', true)]).toEqual(['a', 'b']);
    expect([...toggled(original, 'a', false)]).toEqual([]);
    expect([...original]).toEqual(['a']);
  });
});

describe('tags', () => {
  it('labels a tag by its name and names the untagged group', () => {
    expect(tagLabel('crate:model-core')).toBe('model-core');
    expect(tagLabel('plain')).toBe('plain');
    expect(tagLabel('layer:')).toBe('layer:');
    expect(tagLabel('untagged')).toBe('Untagged');
  });

  it('gives a tag the same style every time and spreads different tags', () => {
    expect(tagStyle('crate:a')).toEqual(tagStyle('crate:a'));
    const styles = ['crate:a', 'crate:b', 'crate:c', 'crate:d'].map((id) => tagStyle(id).hue);
    expect(new Set(styles).size).toBe(4);
    expect(tagStyle('crate:a').pattern).toBeGreaterThanOrEqual(0);
    expect(tagStyle('crate:a').pattern).toBeLessThan(6);
    expect(tagColor('crate:a', 'dark')).not.toBe(tagColor('crate:a', 'light'));
  });

  it('shows at most three tags and counts the rest', () => {
    const tags = ['a:1', 'a:2', 'a:3', 'a:4', 'a:5'].map((id) => tag(id));
    const segments = badgeSegments(tags);
    expect(segments.shown).toHaveLength(3);
    expect(segments.more).toBe(2);
    expect(badgeSegments(tags.slice(0, 2)).more).toBe(0);
  });

  it('says in words whether a tag is own or inherited', () => {
    expect(tagsSummary([tag('crate:a'), tag('layer:x', 'inherited')])).toBe('a (own), x (inherited)');
    expect(tagsSummary([])).toBe('No tags');
  });

  it('lists the drawn tags with their counts, most used first', () => {
    const nodes = [
      node('1', { tags: [tag('a:x'), tag('a:y')] }),
      node('2', { tags: [tag('a:y', 'inherited')] }),
    ];
    expect(legendOf(nodes).map((entry) => [entry.label, entry.count])).toEqual([
      ['y', 2],
      ['x', 1],
    ]);
  });
});

describe('labels', () => {
  it('cuts a name by code points, never in the middle of an emoji', () => {
    expect(truncate('abcdefghij', 5)).toBe('abcd…');
    expect(truncate('ab', 5)).toBe('ab');
    expect(truncate('😀😀😀😀', 3)).toBe('😀😀…');
  });

  it('reads the state of a box from the server flags', () => {
    expect(stateOf(node('a', { expandable: true, size: 4 }), false)).toBe('collapsed');
    expect(stateOf(node('a', { size: 4 }), false)).toBe('open');
    expect(stateOf(node('a'), false)).toBe('leaf');
    expect(stateOf(node('a', { size: 9 }), true)).toBe('leaf');
  });

  it('puts a state glyph and a delta in the label', () => {
    expect(nodeLabel(node('m', { expandable: true, size: 2 }), false, false)).toBe('▸ m');
    expect(nodeLabel(node('m', { size: 2 }), false, false)).toBe('▾ m');
    expect(nodeLabel(node('f', { changed: true, changedCount: 1 }), false, true)).toBe('Δ f');
    expect(nodeLabel(node('f', { changed: true, changedCount: 1 }), false, false)).toBe('f');
    expect(nodeLabel(node('tag:a:x', { name: 'Layer: X', size: 3 }), true, false)).toBe('Layer: X\n3 entities');
  });

  it('chips a container with its change count, collapsed or open, and never a leaf', () => {
    const collapsed = node('c', { expandable: true, size: 5, changedCount: 3, changed: true });
    expect(changeChip(collapsed, false, true)).toBe('Δ 3 changed');
    expect(changeChip({ ...collapsed, expandable: false }, false, true)).toBe('Δ 3');
    expect(changeChip(node('f', { changedCount: 1, changed: true }), false, true)).toBeNull();
    expect(changeChip(collapsed, false, false)).toBeNull();
    expect(changeChip(node('t', { size: 4, changedCount: 2 }), true, true)).toBe('Δ 2 changed');
  });
});

describe('mapSummary', () => {
  const map = (extra: Partial<MapData>): MapData => ({
    mode: 'containment',
    nodes: [node('a', { changedCount: 2 }), node('b', { parent: 'a', changedCount: 2 })],
    edges: [{ from: 'a', to: 'b', weight: 1 }],
    roots: ['a'],
    changedRoots: [],
    capped: false,
    ...extra,
  });

  it('counts boxes and relations, and changes once at the roots', () => {
    expect(mapSummary(map({}))).toBe('2 boxes, 1 relation, 2 changed');
  });

  it('says when an expansion was left out', () => {
    expect(mapSummary(map({ capped: true }))).toContain('left out');
  });

  it('does not add changes up across tag nodes', () => {
    expect(mapSummary(map({ mode: 'tag' }))).toBe('2 boxes, 1 relation');
  });
});

describe('edgeWidth', () => {
  it('grows with the weight, within bounds', () => {
    expect(edgeWidth(1)).toBe(1.5);
    expect(edgeWidth(8)).toBeGreaterThan(edgeWidth(2));
    expect(edgeWidth(1_000_000)).toBe(8);
    expect(edgeWidth(0)).toBe(1.5);
  });
});

describe('badge geometry', () => {
  it('draws one slice per tag around the centre, each from the previous end to the next', () => {
    const slices = [0, 1, 2].map((i) => slicePath(i, 3));
    expect(new Set(slices).size).toBe(3);
    expect(slices[0]).toMatch(/^M10 10L10\.00 1\.50A8\.5 8\.5 0 0 1 /);
    expect(slices[2]?.endsWith('10.00 1.50Z')).toBe(true);
  });

  it('gives a tag a CSS-safe pattern id that differs per tag', () => {
    expect(tagPatternId('crate:a')).toMatch(/^map-pt-[0-9a-z]+$/);
    expect(tagPatternId('crate:a')).not.toBe(tagPatternId('crate:b'));
  });
});

describe('real tag looks', () => {
  const defined = (id: string, name: string, color: string, pattern: number): Tag => ({
    id,
    conceptId: 'layer',
    name,
    color,
    pattern,
    description: '',
    rules: [],
    generated: false,
  });
  const catalog = {
    definitions: { version: 1, concepts: [], tags: [defined('domain', 'Domain', 'domain', 2)], assignments: [], exclusions: [], providers: [] },
    generatedTags: [defined('crate:core', 'core', 'h3', 1)],
    providedConcepts: [],
    providedTags: [defined('churn', 'High churn', 'hotspot', 4)],
    providers: [],
    consumers: [],
    crates: [],
  } as TagCatalog;
  const looks = looksOf(catalog);

  it('takes name, colour token and pattern from the tag definitions, generated and provided included', () => {
    expect(lookOf(looks, 'domain')).toEqual({ label: 'Domain', color: 'var(--tag-domain)', pattern: 2 });
    expect(lookOf(looks, 'crate:core').label).toBe('core');
    expect(lookOf(looks, 'churn').pattern).toBe(4);
  });

  it('keeps a stable hash look for a tag with no definition, such as the untagged group', () => {
    expect(lookOf(looks, 'untagged').label).toBe('Untagged');
    expect(lookOf(looks, 'untagged')).toEqual(lookOf(looks, 'untagged'));
  });

  it('names tag boxes after their tag, and leaves a containment map alone', () => {
    const tagNode = node('tag:domain', { name: 'domain', kind: 'tag', tags: [tag('domain')] });
    const tagged: MapData = { mode: 'tag', nodes: [tagNode], edges: [], roots: [], changedRoots: [], capped: false };
    expect(withLabels(tagged, looks).nodes[0]?.name).toBe('Domain');
    const contained: MapData = { ...tagged, mode: 'containment' };
    expect(withLabels(contained, looks)).toBe(contained);
  });

  it('labels the legend and the badge summary with the tag names', () => {
    const nodes = [node('a', { tags: [tag('domain')] })];
    expect(legendOf(nodes, looks).map((entry) => entry.label)).toEqual(['Domain']);
    expect(tagsSummary([tag('domain', 'inherited')], looks)).toBe('Domain (inherited)');
  });
});
