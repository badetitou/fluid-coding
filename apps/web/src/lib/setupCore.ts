import type { PluginManifest, SetupProposal } from '@fluid-coding/contracts';
import { isRemoteRepoUrl, looksLikeRemoteUrl } from './setupRemote';

export type SetupMode = 'guided' | 'chat';

export interface ChatHints {
  name: string;
  root: string;
  remoteUrl: string;
  invalidRemoteUrl: string;
  kind: 'local' | 'pharo';
}

const languagePatterns: ReadonlyArray<readonly [RegExp, string]> = [
  [/\.tsx?$/, 'typescript'],
  [/\.jsx?$/, 'javascript'],
  [/\.java$/, 'java'],
  [/pom\.xml$/, 'java'],
  [/\.tonel$/, 'pharo'],
  [/\.py$/, 'python'],
  [/go\.mod$/, 'go'],
];

/** Deterministic language detection from a file list (the filesystem scan's shape). */
export function languagesFromFiles(files: readonly string[]): string[] {
  const found = new Set<string>();
  for (const file of files) {
    for (const [pattern, language] of languagePatterns) {
      if (pattern.test(file)) found.add(language);
    }
  }
  return [...found].sort();
}

/** Chat text is untrusted: a URL is never a path, and only wording is taken from the text. */
export function parseChat(text: string): ChatHints {
  const urlToken =
    text
      .trim()
      .split(/\s+/)
      .find((token) => looksLikeRemoteUrl(token))
      ?.replace(/[.,;:]+$/, '') ?? '';
  const remoteUrl = isRemoteRepoUrl(urlToken) ? urlToken : '';
  const invalidRemoteUrl = !remoteUrl ? urlToken : '';
  const pathToken = text.match(/(?:~\/|\/)[\w.@/-]+/)?.[0] ?? '';
  const root = remoteUrl || invalidRemoteUrl ? '' : pathToken.replace(/[.,;:]+$/, '');
  const name = text.match(/\bproject\s+(?:called\s+|named\s+)?([\w.-]+)/i)?.[1] ?? '';
  return {
    name,
    root,
    remoteUrl,
    invalidRemoteUrl,
    kind: remoteUrl ? 'pharo' : 'local',
  };
}

export const sensitivePermissions = ['workspace:write', 'network:out', 'process:spawn'] as const;

export function requiredPermissions(
  proposal: SetupProposal,
  plugins: readonly PluginManifest[],
): string[] {
  // The proposal is authoritative: the server derives these from enabled plugin manifests.
  const declared = proposal.permissions ?? [];
  if (declared.length) return [...new Set(declared)].sort();
  const enabled = new Set(proposal.plugins.filter((choice) => choice.enabled).map((choice) => choice.id));
  const required = new Set<string>();
  for (const plugin of plugins) {
    if (!enabled.has(plugin.id)) continue;
    for (const permission of plugin.permissions) {
      if ((sensitivePermissions as readonly string[]).includes(permission)) required.add(permission);
    }
  }
  return [...required].sort();
}

export function missingPermissions(
  proposal: SetupProposal,
  allowed: readonly string[],
  plugins: readonly PluginManifest[],
): string[] {
  return requiredPermissions(proposal, plugins).filter((permission) => !allowed.includes(permission));
}
