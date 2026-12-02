import type { ReviewTabEntry } from '@fluid-coding/contracts';

/** What the tab route shows for a URL segment: the tab, a redirect to the first tab, or nothing. */
export type TabResolution =
  | { kind: 'show'; tab: ReviewTabEntry }
  | { kind: 'redirect'; to: string }
  | { kind: 'empty' };

/** No segment or an unknown one (a removed plugin, an old bookmark) lands on the first tab. */
export function resolveReviewTab(tabs: ReviewTabEntry[], id: string | undefined): TabResolution {
  const tab = id ? tabs.find((candidate) => candidate.id === id) : undefined;
  if (tab) return { kind: 'show', tab };
  const first = tabs[0];
  return first ? { kind: 'redirect', to: first.id } : { kind: 'empty' };
}

/** One line per refused plugin, naming its file so the user can fix it. */
export function pluginErrorLines(errors: { path: string; message: string }[]): string[] {
  return errors.map((error) => `${error.path}: ${error.message}`);
}
