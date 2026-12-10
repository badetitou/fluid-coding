import type {
  RulePreview,
  TagCatalog,
  TagDefinitions,
  TagProviderStatus,
  TagReport,
  TagResolveResponse,
} from '@fluid-coding/contracts';

// Mock mode (`pnpm dev` without a server) keeps the definitions in memory. There is no Model to resolve
// against, so the report and the previews are empty: the page is about editing, and shows every state.

let definitions: TagDefinitions = {
  version: 1,
  concepts: [],
  tags: [],
  assignments: [],
  exclusions: [],
  providers: [],
};
let provider: TagProviderStatus = {
  id: 'mock-analysis',
  label: 'Mock analysis',
  enabled: true,
  state: 'ok',
  computedAt: Math.floor(Date.now() / 1000) - 240,
  error: null,
  entityCount: 0,
};

function catalog(): TagCatalog {
  return {
    definitions: structuredClone(definitions),
    generatedTags: [],
    providedConcepts: [],
    providedTags: [],
    providers: [{ ...provider, enabled: definitions.providers.find((p) => p.id === provider.id)?.enabled ?? true }],
    consumers: [{ id: 'structure', label: 'Structure', enabled: true }],
    crates: ['core', 'cli'],
  };
}

export const mockTags = {
  catalog: (): TagCatalog => catalog(),
  save(next: TagDefinitions): TagCatalog {
    definitions = structuredClone(next);
    return catalog();
  },
  report: (): TagReport => ({
    concepts: definitions.concepts.map((concept) => ({
      conceptId: concept.id,
      inScope: 0,
      tags: definitions.tags
        .filter((tag) => tag.conceptId === concept.id)
        .map((tag) => ({ tagId: tag.id, carriers: 0, own: 0, inherited: 0, manual: 0 })),
      conflicts: [],
      unmatched: 0,
      unmatchedSample: [],
    })),
    rules: [],
    orphans: [],
  }),
  preview: (): RulePreview => ({ count: 0, sample: [] }),
  // Every key counts as a known entity, so assigning by hand works without a Model.
  resolve: (keys: string[]): TagResolveResponse => ({
    generation: 'mock:0',
    tags: Object.fromEntries(keys.map((key) => [key, []])),
  }),
  setProvider(enabled: boolean): TagProviderStatus {
    provider = { ...provider, enabled, state: enabled ? 'ok' : 'disabled' };
    return provider;
  },
  recompute(): TagProviderStatus {
    provider = { ...provider, state: 'ok', computedAt: Math.floor(Date.now() / 1000), error: null };
    return provider;
  },
};
