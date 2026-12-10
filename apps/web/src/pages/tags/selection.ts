import type { TagCatalog, TagDefinitions } from '@fluid-coding/contracts';
import { conceptViews } from './model';

/** What the Tags page has open: a concept, or one of its tags. */
export interface Selection {
  conceptId: string | null;
  tagId: string | null;
}

export const NO_SELECTION: Selection = { conceptId: null, tagId: null };

/** Keeps a selection pointing at something that exists; falls back to the first concept, or nothing. */
export function validSelection(selection: Selection, draft: TagDefinitions, catalog: TagCatalog): Selection {
  const views = conceptViews(draft, catalog);
  const view = views.find((candidate) => candidate.concept.id === selection.conceptId) ?? views[0];
  if (!view) return NO_SELECTION;
  const tag = view.tags.find((candidate) => candidate.id === selection.tagId);
  return { conceptId: view.concept.id, tagId: tag ? tag.id : null };
}
