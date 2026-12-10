import type { TagCatalog, TagRef, TagsMapMode, TagsMapNode, TagsMapRequest, TagsMapResponse } from '@fluid-coding/contracts';

// Pure view logic of the architectural map (ADR-0081). The server decides the nodes, the containment, the
// lifted edges and their weights; this file only turns the answer into what the page draws and reads.

export type MapData = NonNullable<TagsMapResponse['map']>;
export type MapNode = TagsMapNode;
export type Seed = 'all' | 'changed' | 'none';

export const MAX_BADGE_TAGS = 3;
export const SEEDS: readonly { id: Seed; label: string }[] = [
  { id: 'all', label: 'All workspace crates' },
  { id: 'changed', label: 'Changed in current diff' },
  { id: 'none', label: 'No seed' },
];

/** The question for a seed, or `null` when the seed draws nothing (so no request is made). */
export function buildRequest(
  seed: Seed,
  mode: TagsMapMode,
  expanded: ReadonlySet<string>,
  changedRoots: readonly string[],
): TagsMapRequest | null {
  if (seed === 'none') return null;
  if (seed === 'changed' && changedRoots.length === 0) return null;
  return {
    roots: seed === 'changed' ? [...changedRoots] : [],
    expanded: [...expanded].sort(),
    mode,
  };
}

/** A stable string of a request, for effects and caches. */
export function requestKey(request: TagsMapRequest | null): string {
  return request ? JSON.stringify(request) : 'none';
}

export function toggled(set: ReadonlySet<string>, key: string, on: boolean): Set<string> {
  const next = new Set(set);
  if (on) next.add(key);
  else next.delete(key);
  return next;
}

// ---------------------------------------------------------------- containment

export function byKey(nodes: readonly MapNode[]): Map<string, MapNode> {
  return new Map(nodes.map((node) => [node.key, node]));
}

/** Children per parent key (`''` for the roots), in the server's order. */
export function childrenOf(nodes: readonly MapNode[]): Map<string, MapNode[]> {
  const children = new Map<string, MapNode[]>();
  for (const node of nodes) {
    const list = children.get(node.parent ?? '') ?? [];
    list.push(node);
    children.set(node.parent ?? '', list);
  }
  return children;
}

/** `selected` when it is still drawn, else its nearest drawn container from the previous map, else none. */
export function reconcileSelection(selected: string | null, previous: readonly MapNode[], next: readonly MapNode[]): string | null {
  if (selected === null) return null;
  const now = byKey(next);
  if (now.has(selected)) return selected;
  const before = byKey(previous);
  for (let at = before.get(selected)?.parent; at !== undefined; at = before.get(at)?.parent) {
    if (now.has(at)) return at;
  }
  return null;
}

/** The next key in `keys` after `current` in direction `dir`, wrapping; the first (or last) when none. */
export function stepKey(keys: readonly string[], current: string | null, dir: 1 | -1): string | null {
  if (keys.length === 0) return null;
  const at = current === null ? -1 : keys.indexOf(current);
  if (at < 0) return keys[dir === 1 ? 0 : keys.length - 1] ?? null;
  return keys[(at + dir + keys.length) % keys.length] ?? null;
}

// ---------------------------------------------------------------- tags

/** The label of a tag id: `crate:model-core` reads `model-core`; `untagged` reads `Untagged`. */
export function tagLabel(tagId: string): string {
  if (tagId === 'untagged') return 'Untagged';
  const cut = tagId.indexOf(':');
  return cut >= 0 && cut < tagId.length - 1 ? tagId.slice(cut + 1) : tagId;
}

/** How one tag is drawn: its name, a CSS colour and the pattern cue (never colour alone). */
export interface TagLook {
  label: string;
  /** A CSS colour: the theme token of the tag definition, or a hash hue for a tag with no definition. */
  color: string;
  pattern: number;
}
export type TagLooks = ReadonlyMap<string, TagLook>;

/** The look of every tag the catalog knows: the user's, the generated and the provided ones. */
export function looksOf(catalog: TagCatalog): TagLooks {
  const all = [...catalog.generatedTags, ...catalog.definitions.tags, ...catalog.providedTags];
  return new Map(
    all.map((tag) => [
      tag.id,
      {
        label: tag.name,
        color: `var(--tag-${tag.color})`,
        pattern: tag.pattern,
      },
    ]),
  );
}

/** The look of `tagId`; a tag without a definition (`untagged`, a removed tag) keeps a stable hash look. */
export function lookOf(looks: TagLooks, tagId: string): TagLook {
  const known = looks.get(tagId);
  if (known) return known;
  const { hue, pattern } = tagStyle(tagId);
  return {
    label: tagLabel(tagId),
    color: `light-dark(hsl(${hue} 62% 34%), hsl(${hue} 72% 66%))`,
    pattern,
  };
}

/** The map with tag nodes named after their tag definition (the server names them by id). */
export function withLabels(map: MapData, looks: TagLooks): MapData {
  if (map.mode !== 'tag') return map;
  return {
    ...map,
    nodes: map.nodes.map((node) => ({
      ...node,
      name: lookOf(looks, node.tags[0]?.tagId ?? node.name).label,
    })),
  };
}

function hash(text: string): number {
  let value = 2166136261;
  for (let i = 0; i < text.length; i += 1) {
    value = Math.imul(value ^ text.charCodeAt(i), 16777619);
  }
  return value >>> 0;
}

export const PATTERNS = 6;

/** One colour and one pattern per tag id, the same wherever and whenever the tag is drawn. */
export function tagStyle(tagId: string): { hue: number; pattern: number } {
  const value = hash(tagId);
  return {
    hue: (value * 137) % 360,
    pattern: Math.floor(value / 360) % PATTERNS,
  };
}

/** An SVG-safe id of the fill pattern of a tag. */
export function tagPatternId(tagId: string): string {
  return `map-pt-${hash(tagId).toString(36)}`;
}

/** Path of slice `index` of `count` on a badge of radius `r` centred at `c` (a full circle is drawn for one). */
export function slicePath(index: number, count: number, r = 8.5, c = 10): string {
  const at = (step: number) => {
    const angle = (step / count) * Math.PI * 2 - Math.PI / 2;
    return `${(c + r * Math.cos(angle)).toFixed(2)} ${(c + r * Math.sin(angle)).toFixed(2)}`;
  };
  return `M${c} ${c}L${at(index)}A${r} ${r} 0 0 1 ${at(index + 1)}Z`;
}

export function tagColor(tagId: string, scheme: 'light' | 'dark'): string {
  const { hue } = tagStyle(tagId);
  return scheme === 'dark' ? `hsl(${hue} 72% 66%)` : `hsl(${hue} 62% 34%)`;
}

export interface Segments {
  shown: readonly TagRef[];
  /** Tags past the third, printed as `+N`. */
  more: number;
}

/** At most three tags on a badge, the rest counted. */
export function badgeSegments(tags: readonly TagRef[]): Segments {
  return {
    shown: tags.slice(0, MAX_BADGE_TAGS),
    more: Math.max(0, tags.length - MAX_BADGE_TAGS),
  };
}

/** Hollow (inherited) tags are drawn as a ring; every other origin is filled. */
export function isHollow(tag: TagRef): boolean {
  return tag.origin === 'inherited';
}

/** Words for a screen reader and for the legend: colour is never the only carrier. */
export function tagsSummary(tags: readonly TagRef[], looks: TagLooks = new Map()): string {
  if (tags.length === 0) return 'No tags';
  return tags.map((tag) => `${lookOf(looks, tag.tagId).label} (${isHollow(tag) ? 'inherited' : 'own'})`).join(', ');
}

export interface LegendEntry {
  tagId: string;
  label: string;
  count: number;
}

/** The tags drawn now with how many nodes carry each, most used first. */
export function legendOf(nodes: readonly MapNode[], looks: TagLooks = new Map()): LegendEntry[] {
  const counts = new Map<string, number>();
  for (const node of nodes) {
    for (const tag of node.tags) counts.set(tag.tagId, (counts.get(tag.tagId) ?? 0) + 1);
  }
  return [...counts]
    .map(([tagId, count]) => ({
      tagId,
      label: lookOf(looks, tagId).label,
      count,
    }))
    .sort((a, b) => b.count - a.count || a.label.localeCompare(b.label));
}

// ---------------------------------------------------------------- labels

/** Code-point safe cut with an ellipsis. */
export function truncate(text: string, max = 26): string {
  const points = Array.from(text);
  return points.length > max ? `${points.slice(0, max - 1).join('')}…` : text;
}

export type NodeState = 'collapsed' | 'open' | 'leaf';

export function stateOf(node: MapNode, tagMode: boolean): NodeState {
  if (tagMode) return 'leaf';
  if (node.expandable) return 'collapsed';
  return node.size > 1 ? 'open' : 'leaf';
}

/** The text drawn in the box: a state glyph, a Δ for a changed leaf, then the cut name. */
export function nodeLabel(node: MapNode, tagMode: boolean, showChanges: boolean): string {
  if (tagMode) return `${truncate(node.name)}\n${plural(node.size, 'entity', 'entities')}`;
  const state = stateOf(node, false);
  const glyph = state === 'open' ? '▾ ' : state === 'collapsed' ? '▸ ' : '';
  const delta = showChanges && state === 'leaf' && node.changed ? 'Δ ' : '';
  return `${glyph}${delta}${truncate(node.name)}`;
}

/** The change chip of a container: `Δ 3 changed` collapsed, `Δ 3` in an open header. */
export function changeChip(node: MapNode, tagMode: boolean, showChanges: boolean): string | null {
  const state = stateOf(node, tagMode);
  if (!showChanges || node.changedCount === 0) return null;
  if (state === 'leaf' && !tagMode) return null;
  return state === 'open' ? `Δ ${node.changedCount}` : `Δ ${node.changedCount} changed`;
}

/** Line width of an edge, growing with the logarithm of its weight so one heavy edge does not hide the rest. */
export function edgeWidth(weight: number): number {
  return Math.round((1.5 + Math.min(6.5, Math.log2(Math.max(1, weight)) * 0.9)) * 10) / 10;
}

export function plural(count: number, one: string, many: string): string {
  return `${count} ${count === 1 ? one : many}`;
}

/** What the placeholder panel shows for an entity: key, kind, file, tags (ADR-0081, Inspector is #322). */
export function panelRows(node: MapNode): { label: string; value: string }[] {
  return [
    { label: 'Key', value: node.key },
    { label: 'Kind', value: node.kind },
    { label: 'File', value: node.file ?? 'none' },
  ];
}

/** Summary line of the toolbar. */
export function mapSummary(map: MapData): string {
  const edges = plural(map.edges.length, 'relation', 'relations');
  const roots = map.mode === 'containment' ? map.nodes.filter((node) => !node.parent) : [];
  const changed = roots.reduce((sum, node) => sum + node.changedCount, 0);
  const tail = changed > 0 ? `, ${changed} changed` : '';
  return `${plural(map.nodes.length, 'box', 'boxes')}, ${edges}${tail}${map.capped ? ' (an expansion was left out to keep the map readable)' : ''}`;
}
