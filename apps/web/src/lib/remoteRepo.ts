import type { ForgeKind } from '@fluid-coding/contracts';

/** A repo on a connected platform. Derived from git `origin`, never from credentials. */
export interface ForgeRepoLink {
  kind: ForgeKind;
  label: string;
  slug: string;
  url: string;
}

function cleanPath(path: string): string {
  return path.replace(/\/+$/, '').replace(/\.git$/, '');
}

/**
 * Turn a git remote into a browsable platform link. Mirrors the Rust `github_slug` /
 * `gitlab_slug` parsing, then builds the canonical HTTPS project URL.
 * `null` means the remote is not a recognised forge repository.
 */
export function forgeRepoLink(remoteUrl: string | null | undefined): ForgeRepoLink | null {
  if (!remoteUrl) return null;
  const remote = remoteUrl.trim();
  if (!remote || /\s/.test(remote)) return null;

  let host: string;
  let path: string;
  let scheme = 'https';

  if (remote.startsWith('git@')) {
    const rest = remote.slice('git@'.length);
    const colon = rest.indexOf(':');
    if (colon < 0) return null;
    host = rest.slice(0, colon);
    path = rest.slice(colon + 1);
  } else if (remote.startsWith('ssh://git@')) {
    const rest = remote.slice('ssh://git@'.length);
    const slash = rest.indexOf('/');
    if (slash < 0) return null;
    host = rest.slice(0, slash);
    path = rest.slice(slash + 1);
  } else {
    const match = /^(https?):\/\/([^/?#]+)\/(.+)$/.exec(remote);
    if (!match) return null;
    const [, protocol, matchedHost, matchedPath] = match;
    if (!protocol || !matchedHost || !matchedPath) return null;
    scheme = protocol === 'http' ? 'http' : 'https';
    host = matchedHost;
    path = matchedPath.split(/[?#]/)[0] ?? '';
    const at = host.lastIndexOf('@');
    if (at >= 0) host = host.slice(at + 1);
  }

  host = host.toLowerCase();
  path = cleanPath(path);
  const segments = path.split('/');
  if (!host || !path || segments.some((part) => !part || part === '.' || part === '..')) {
    return null;
  }

  if (host === 'github.com' || host === 'www.github.com') {
    if (segments.length !== 2) return null;
    const slug = segments.join('/');
    return { kind: 'github', label: 'GitHub', slug, url: `https://github.com/${slug}` };
  }

  if (segments.length < 2) return null;
  return { kind: 'gitlab', label: 'GitLab', slug: path, url: `${scheme}://${host}/${path}` };
}
