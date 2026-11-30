import {
  projectPharoConfigSchema,
  remoteRepoUrlSchema,
  setupGuidedInputSchema,
  setupProposalSchema,
  type SetupGuidedInput,
  type SetupProposal,
} from '@fluid-coding/contracts';

// Pure, lexical helpers for the remote-only Pharo front door. The server remains authoritative;
// these keep the mock UI honest and stop URL-looking text from ever reaching the folder scanner.

const URL_SCHEMES = ['http://', 'https://', 'ssh://', 'git://'] as const;

/** Broad lexical test: also matches URLs that fail validation, so they can be shown as errors. */
export function looksLikeRemoteUrl(value: string): boolean {
  const text = value.trim().toLowerCase();
  return text.startsWith('git@') || URL_SCHEMES.some((scheme) => text.startsWith(scheme));
}

export function isRemoteRepoUrl(value: string): boolean {
  return remoteRepoUrlSchema.safeParse(value.trim()).success;
}

export function repoNameFromRemoteUrl(value: string): string {
  if (!isRemoteRepoUrl(value)) return '';
  const trimmed = value.trim().replace(/\/+$/, '').replace(/\.git$/, '');
  return trimmed.split('/').at(-1) ?? '';
}

/** Deterministic guided input for a validated URL: no scan, no local path and no invented values. */
export function remoteGuidedInput(url: string, requestedName = ''): SetupGuidedInput {
  const remote = url.trim();
  if (!isRemoteRepoUrl(remote)) {
    throw new Error(`Invalid repository URL: ${remote}`);
  }
  const name = requestedName.trim() || repoNameFromRemoteUrl(remote) || 'project';
  const key =
    name
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, '-')
      .replace(/^-|-$/g, '') || 'project';
  return setupGuidedInputSchema.parse({
    name,
    root: `~/.fluid-coding/projects/${key}`,
    kind: 'pharo',
    pharoConfig: projectPharoConfigSchema.parse({ mode: 'plexus' }),
    repos: [{ repoKey: key, remoteUrl: remote }],
    languages: ['pharo'],
    plugins: ['pharo-live'],
    trust: 'propose',
    taskProvider: 'github',
  });
}

/** The mock proposal mirrors the server's deterministic Pharo branch, including explicit consent. */
export function remoteProposal(url: string, requestedName = ''): SetupProposal {
  const guided = remoteGuidedInput(url, requestedName);
  return setupProposalSchema.parse({
    source: 'deterministic',
    project: { name: guided.name, root: guided.root },
    kind: 'pharo',
    pharoConfig: guided.pharoConfig,
    repos: guided.repos.map((repo) => ({
      repoKey: repo.repoKey,
      remoteUrl: repo.remoteUrl,
      languages: guided.languages,
    })),
    plugins: [
      {
        id: 'pharo-live',
        enabled: true,
        reason: 'Remote Pharo project uses the declared PLexus provider',
      },
    ],
    permissions: ['network:out', 'process:spawn'],
    trust: guided.trust,
    taskProvider: 'github',
    questions: [],
    warnings: [
      'Remote Pharo project: no checkout or Tonel files are read or written.',
      'The metadata root is created only when Create project is applied.',
    ],
  });
}
