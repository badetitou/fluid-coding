/**
 * The colour a CSS value (`var(--tag-domain)`, `light-dark(...)`) paints now, as the browser resolves it.
 * Cytoscape cannot read CSS variables; `null` when there is no document or the value does not resolve.
 */
export function resolveColor(css: string): string | null {
  if (typeof document === 'undefined' || !document.body) return null;
  const probe = document.createElement('span');
  probe.style.color = css;
  probe.style.display = 'none';
  document.body.append(probe);
  const resolved = getComputedStyle(probe).color;
  probe.remove();
  return resolved || null;
}
