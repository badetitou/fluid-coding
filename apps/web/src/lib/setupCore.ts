import type { PluginManifest, SetupProposal } from '@fluid-coding/contracts';

export type SetupMode = 'guided' | 'chat';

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

/** Chat text is untrusted: only a path-looking token and a project name are extracted. */
export function parseChat(text: string): { name: string; root: string } {
  const root = text.match(/(?:~\/|\/)[\w.@/-]+/)?.[0] ?? '';
  const name = text.match(/\bproject\s+(?:called\s+|named\s+)?([\w.-]+)/i)?.[1] ?? '';
  return { name, root: root.replace(/[.,;:]+$/, '') };
}

export const sensitivePermissions = ['workspace:write', 'network:out', 'process:spawn'] as const;

export function requiredPermissions(
  proposal: SetupProposal,
  plugins: readonly PluginManifest[],
): string[] {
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
