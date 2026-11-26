/** Eager-safe entry-point helper: link to /analysis without pulling in the canvas. */
export function analysisHref(ids: readonly string[]): string {
  return ids.length ? `/analysis?ids=${ids.join(',')}` : '/analysis';
}
