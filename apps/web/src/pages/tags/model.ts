import type {
  Tag,
  TagCatalog,
  TagConcept,
  TagDefinitions,
  TagError,
  TagKind,
  TagProviderStatus,
  TagRuleSpec,
} from '@fluid-coding/contracts';

// Pure logic of the Tags page (ADR-0070). Nothing here resolves tags: the server does; this only shapes
// what it sent for display and edits the working copy of the definitions.

export const TAG_KINDS: readonly TagKind[] = ['crate', 'module', 'type', 'function'];

const NAMED_COLORS: ReadonlyArray<readonly [string, string]> = [
  ['domain', 'Teal'],
  ['language', 'Violet'],
  ['surface', 'Amber'],
  ['analysis', 'Blue'],
  ['storage', 'Pink'],
  ['hotspot', 'Orange'],
];

/** Colour choices: six named tokens and ten generated hues. */
export const COLOR_CHOICES: ReadonlyArray<readonly [string, string]> = [
  ...NAMED_COLORS,
  ...Array.from({ length: 10 }, (_, index): readonly [string, string] => [`h${index}`, `Hue ${index + 1}`]),
];

/** Pattern cues, so colour is never the only signal. The index is `Tag.pattern`. */
export const PATTERN_NAMES: readonly string[] = ['Solid', 'Diagonal', 'Dots', 'Cross', 'Lines', 'Checker'];

export type TagSource = 'manual' | 'auto' | 'generated' | 'plugin';

export interface ConceptView {
  concept: TagConcept;
  /** Generated tags first, then the stored (or provided) ones, as the editor lists them. */
  tags: Tag[];
  provided: boolean;
}

/** The concepts the page lists: the working copy's own, then each provider's (read-only). */
export function conceptViews(draft: TagDefinitions, catalog: TagCatalog): ConceptView[] {
  const own = draft.concepts.map((concept) => ({
    concept,
    provided: false,
    tags: [
      ...catalog.generatedTags.filter((tag) => tag.conceptId === concept.id),
      ...draft.tags.filter((tag) => tag.conceptId === concept.id),
    ],
  }));
  const provided = catalog.providedConcepts.map((concept) => ({
    concept,
    provided: true,
    tags: catalog.providedTags.filter((tag) => tag.conceptId === concept.id),
  }));
  return [...own, ...provided];
}

export function tagSource(tag: Tag): TagSource {
  if (tag.source) return 'plugin';
  if (tag.generated) return 'generated';
  return tag.rules.length > 0 ? 'auto' : 'manual';
}

/** A CSS value for the tag's colour; the tokens live in `tags.css` (light and dark). */
export function tagColor(tag: Pick<Tag, 'color'>): string {
  return `var(--tag-${tag.color})`;
}

export function patternName(index: number): string {
  return PATTERN_NAMES[index] ?? PATTERN_NAMES[0] ?? 'Solid';
}

export function ruleText(spec: TagRuleSpec): string {
  switch (spec.type) {
    case 'crate':
      return `crate = ${spec.pattern}`;
    case 'path':
      return `path ~ ${spec.pattern}`;
    case 'name':
      return `name ~ /${spec.pattern}/`;
    case 'kind':
      return `kind = ${spec.kind}`;
    case 'relation':
      return `${spec.relation === 'dependsOn' ? 'depends on' : 'is called by'} ${spec.target}`;
  }
}

export const RULE_TYPES: ReadonlyArray<readonly [TagRuleSpec['type'], string]> = [
  ['crate', 'By crate'],
  ['path', 'By path glob'],
  ['name', 'By name pattern'],
  ['kind', 'By entity kind'],
  ['relation', 'By relation'],
];

export const RULE_HINTS: Record<TagRuleSpec['type'], string> = {
  crate: 'model-lang-*',
  path: 'crates/model-core/**',
  name: '^extract_',
  kind: 'function',
  relation: 'model-core',
};

/** An empty rule of `type`, keeping the value the user already typed when it still fits. */
export function ruleOfType(type: TagRuleSpec['type'], previous?: TagRuleSpec): TagRuleSpec {
  const text = previous && 'pattern' in previous ? previous.pattern : previous?.type === 'relation' ? previous.target : '';
  switch (type) {
    case 'crate':
    case 'path':
    case 'name':
      return { type, pattern: text };
    case 'kind':
      return { type, kind: 'function' };
    case 'relation':
      return { type, relation: previous?.type === 'relation' ? previous.relation : 'dependsOn', target: text };
  }
}

/** Whether the rule has what it needs before the server is asked. */
export function ruleIsBlank(spec: TagRuleSpec): boolean {
  switch (spec.type) {
    case 'kind':
      return false;
    case 'relation':
      return spec.target.trim() === '';
    default:
      return spec.pattern.trim() === '';
  }
}

export function isDirty(draft: TagDefinitions, saved: TagDefinitions): boolean {
  return JSON.stringify(draft) !== JSON.stringify(saved);
}

/** Server problems keyed by the rule, tag or concept they name; problems with no subject are `''`. */
export function errorsBySubject(errors: readonly TagError[]): Map<string, TagError[]> {
  const bySubject = new Map<string, TagError[]>();
  for (const error of errors) {
    const key = error.subject ?? '';
    bySubject.set(key, [...(bySubject.get(key) ?? []), error]);
  }
  return bySubject;
}

/** A valid id (`a-z`, digits, `-`, `_`) from a display name that `taken` does not use yet. */
export function uniqueId(name: string, taken: (id: string) => boolean): string {
  const slug = name
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 48);
  const base = slug === '' ? 'tag' : slug;
  let candidate = base;
  for (let n = 2; taken(candidate); n += 1) candidate = `${base}-${n}`;
  return candidate;
}

export type ProviderTone = 'ok' | 'bad' | 'mid' | 'off';

/** The pill a provider shows: its words and its tone. */
export function providerPill(provider: TagProviderStatus): { label: string; tone: ProviderTone } {
  switch (provider.state) {
    case 'ok':
      return { label: 'Healthy', tone: 'ok' };
    case 'failed':
      return { label: 'Failed, tags are stale', tone: 'bad' };
    case 'disabled':
      return { label: 'Disabled', tone: 'off' };
    case 'idle':
      return { label: 'Not computed yet', tone: 'mid' };
  }
}

/** "4 minutes ago" for a Unix-seconds timestamp; `now` is a parameter so the result is testable. */
export function computedAgo(computedAt: number | null, now: number): string {
  if (computedAt === null) return 'never';
  const seconds = Math.max(0, now - computedAt);
  if (seconds < 60) return 'just now';
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `${minutes} minute${minutes === 1 ? '' : 's'} ago`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours} hour${hours === 1 ? '' : 's'} ago`;
  const days = Math.floor(hours / 24);
  return `${days} day${days === 1 ? '' : 's'} ago`;
}

export function plural(count: number, one: string, many: string): string {
  return `${count} ${count === 1 ? one : many}`;
}
