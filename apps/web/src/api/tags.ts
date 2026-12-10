import {
  rulePreviewSchema,
  tagCatalogSchema,
  tagInvalidSchema,
  tagProviderStatusSchema,
  tagReportSchema,
  tagResolveResponseSchema,
  type RulePreview,
  type TagCatalog,
  type TagDefinitions,
  type TagError,
  type TagKind,
  type TagProviderStatus,
  type TagReport,
  type TagResolveResponse,
  type TagRuleSpec,
} from '@fluid-coding/contracts';
import { mockTags } from '../mock/tags';
import { apiBase, apiMode, getJson, sendJson } from './client';

/** The outcome of a save: the new catalog, or every problem the server found (nothing was written). */
export type SaveResult =
  | { ok: true; catalog: TagCatalog }
  | { ok: false; message: string; errors: TagError[] };

/** The tag manager routes (ADR-0070). Mock mode keeps the definitions in memory. */
export const tagsApi = {
  catalog(): Promise<TagCatalog> {
    if (apiMode === 'mock') return Promise.resolve(mockTags.catalog());
    return getJson<unknown>('/tags').then((value) => tagCatalogSchema.parse(value));
  },

  /** A refused save (422 `tags_invalid`) is a value, not an exception: the page marks each problem. */
  async save(definitions: TagDefinitions): Promise<SaveResult> {
    if (apiMode === 'mock') return { ok: true, catalog: mockTags.save(definitions) };
    const response = await fetch(`${apiBase}/tags`, {
      method: 'PUT',
      headers: { accept: 'application/json', 'content-type': 'application/json' },
      body: JSON.stringify(definitions),
    });
    const body: unknown = await response.json().catch(() => null);
    if (response.ok) return { ok: true, catalog: tagCatalogSchema.parse(body) };
    const invalid = tagInvalidSchema.safeParse(body);
    if (response.status === 422 && invalid.success) {
      return { ok: false, message: invalid.data.error, errors: invalid.data.errors };
    }
    throw new Error(`/tags failed: ${response.status} ${response.statusText}`);
  },

  /** Counts, conflicts, unmatched entities, rule outcomes and orphans for the saved definitions. */
  report(): Promise<TagReport> {
    if (apiMode === 'mock') return Promise.resolve(mockTags.report());
    return getJson<unknown>('/tags/report').then((value) => tagReportSchema.parse(value));
  },

  preview(spec: TagRuleSpec, scope: TagKind[]): Promise<RulePreview> {
    if (apiMode === 'mock') return Promise.resolve(mockTags.preview());
    return sendJson<unknown>('/tags/preview', 'POST', { spec, scope }).then((value) => rulePreviewSchema.parse(value));
  },

  /** The tags of these Model entity keys; a key the Model does not know has no entry. */
  resolve(keys: string[]): Promise<TagResolveResponse> {
    if (apiMode === 'mock') return Promise.resolve(mockTags.resolve(keys));
    return sendJson<unknown>('/tags/resolve', 'POST', { keys }).then((value) => tagResolveResponseSchema.parse(value));
  },

  setProvider(id: string, enabled: boolean): Promise<TagProviderStatus> {
    if (apiMode === 'mock') return Promise.resolve(mockTags.setProvider(enabled));
    return sendJson<unknown>(`/tags/providers/${encodeURIComponent(id)}`, 'PUT', { enabled }).then((value) =>
      tagProviderStatusSchema.parse(value),
    );
  },

  recompute(id: string): Promise<TagProviderStatus> {
    if (apiMode === 'mock') return Promise.resolve(mockTags.recompute());
    return sendJson<unknown>(`/tags/providers/${encodeURIComponent(id)}/recompute`, 'POST', {}).then((value) =>
      tagProviderStatusSchema.parse(value),
    );
  },

  /** Snapshots a provided tag into an editable tag of one of the user's concepts. */
  adopt(tagId: string, conceptId: string): Promise<TagCatalog> {
    if (apiMode === 'mock') return Promise.resolve(mockTags.catalog());
    return sendJson<unknown>('/tags/adopt', 'POST', { tagId, conceptId }).then((value) =>
      tagCatalogSchema.parse(value),
    );
  },
};
