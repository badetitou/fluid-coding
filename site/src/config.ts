export const base = import.meta.env.BASE_URL;

/** Prefix a site-relative path with the GitHub Pages project base. */
export function withBase(path = ''): string {
  const prefix = base.endsWith('/') ? base : `${base}/`;
  const suffix = path.replace(/^\/+/, '');
  return suffix ? `${prefix}${suffix}` : prefix;
}
