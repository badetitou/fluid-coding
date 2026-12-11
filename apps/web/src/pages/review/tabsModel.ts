import type { ReviewTabEntry, ReviewTabKind } from '@fluid-coding/contracts';

/** What the tab route shows for a URL segment: the tab, why it cannot render, a redirect, or nothing. */
export type TabResolution =
  | { kind: 'show'; tab: ReviewTabEntry; renderer: ReviewTabKind }
  | { kind: 'unbound'; tab: ReviewTabEntry; reason: string }
  | { kind: 'redirect'; to: string }
  | { kind: 'moved'; href: string }
  | { kind: 'off'; id: string; first: string }
  | { kind: 'empty' };

/** The renderer of a bound tab; `null` for an unbound one (the server lists it with a reason). */
export function tabRenderer(tab: ReviewTabEntry): ReviewTabKind | null {
  return tab.bound && tab.renderer ? tab.renderer : null;
}

/** Why a tab cannot render, for the bar tooltip and the tab page. */
export function unboundReason(tab: ReviewTabEntry): string {
  return tab.unboundReason ?? 'its view is not bound to an analysis result';
}

/** Ids of the built-in tabs. One missing from the catalog is switched off for the project, not unknown. */
const BUILTIN_TAB_IDS: ReadonlySet<string> = new Set([
  'changes',
  'structure-matrix',
  'structure-graph',
  'architectural-map',
]);

/** Tabs that now live on another page; a bookmark to the old review URL lands on the new page. */
const MOVED_TAB_HREFS: Record<string, string> = {
  analysis: '/ai-review/session-analysis',
};

/** URLs the built-in tabs had before R4e; they keep working when the new id exists. */
const LEGACY_TAB_IDS: Record<string, string> = {
  structure: 'structure-matrix',
  graph: 'structure-graph',
};

/**
 * No segment or an unknown one (a removed plugin, an old bookmark) lands on the first tab that can
 * render. An unbound tab named in the URL explains itself instead of redirecting.
 */
export function resolveReviewTab(tabs: ReviewTabEntry[], id: string | undefined): TabResolution {
  const tab = id ? tabs.find((candidate) => candidate.id === id) : undefined;
  const renderer = tab ? tabRenderer(tab) : null;
  if (tab && renderer) return { kind: 'show', tab, renderer };
  const moved = id ? MOVED_TAB_HREFS[id] : undefined;
  if (moved) return { kind: 'moved', href: moved };
  if (tab) return { kind: 'unbound', tab, reason: unboundReason(tab) };
  const legacy = id ? LEGACY_TAB_IDS[id] : undefined;
  if (legacy && tabs.some((candidate) => candidate.id === legacy)) return { kind: 'redirect', to: legacy };
  const first = tabs.find((candidate) => tabRenderer(candidate) !== null);
  if (id && first && BUILTIN_TAB_IDS.has(id)) return { kind: 'off', id, first: first.id };
  return first ? { kind: 'redirect', to: first.id } : { kind: 'empty' };
}

/** One line per refused plugin, naming its file so the user can fix it. */
export function pluginErrorLines(errors: { path: string; message: string }[]): string[] {
  return errors.map((error) => `${error.path}: ${error.message}`);
}
