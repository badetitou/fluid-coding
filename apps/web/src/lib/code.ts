import type { Miller } from '@fluid-coding/contracts';

/** What the user picked in the miller columns. Null means "let the server choose the first". */
export interface MillerSelection {
  package: string | null;
  classKey: string | null;
  method: string | null;
}

export const defaultMillerSelection: MillerSelection = {
  package: null,
  classKey: null,
  method: null,
};

/** Tags shown above the source: the selected class's tags plus the selected method's tags. */
export function selectedTags(listing: Miller, methodKey: string | null): string[] {
  const klass = listing.classes.find((item) => item.key === listing.selectedClass);
  const method = listing.methods.find((item) => item.key === methodKey);
  return [...new Set([...(klass?.tags ?? []), ...(method?.tags ?? [])])];
}
