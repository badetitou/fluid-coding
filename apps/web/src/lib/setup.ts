import {
  pluginManifestSchema,
  setupApplyRequestSchema,
  setupApplyResultSchema,
  setupGuidedInputSchema,
  setupProposalSchema,
  setupRequestSchema,
  setupStatusSchema,
  type PluginManifest,
  type SetupApplyRequest,
  type SetupGuidedInput,
  type SetupPluginChoice,
  type SetupProposal,
  type SetupRepoProposal,
  type SetupRequest,
} from '@fluid-coding/contracts';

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

function mockFilesFor(root: string): string[] {
  const key = root.toLowerCase();
  if (key.includes('pharo') || key.includes('smalltalk')) {
    return ['README.md', 'src/Core.tonel', 'src/Web.tonel'];
  }
  if (key.includes('java') || key.includes('backend')) {
    return ['pom.xml', 'src/main/java/App.java', 'README.md'];
  }
  if (key.includes('web') || key.includes('js')) {
    return ['package.json', 'src/index.js', 'README.md'];
  }
  return ['package.json', 'tsconfig.json', 'src/main.ts', 'README.md'];
}

function pluginIdForLanguage(language: string): string | undefined {
  if (language === 'typescript') return 'ts-static';
  if (language === 'java') return 'java-static';
  if (language === 'pharo') return 'pharo-static';
  return undefined;
}

/** Small registry fixture so the UI is demoable without a backend. */
export function mockSetupPlugins(): PluginManifest[] {
  return pluginManifestSchema.array().parse([
    { id: 'ts-static', label: 'TypeScript static provider', kind: 'language', version: '0.1.0', capabilities: ['typescript'] },
    { id: 'java-static', label: 'Java static provider', kind: 'language', version: '0.1.0', capabilities: ['java'] },
    { id: 'pharo-static', label: 'Pharo static provider', kind: 'language', version: '0.1.0', capabilities: ['pharo'] },
    { id: 'fake-agent', label: 'Fake agent', kind: 'agent', version: '0.1.0', capabilities: ['patches'], permissions: ['workspace:read', 'workspace:write'] },
  ]);
}

export function mockSetupStatus() {
  return setupStatusSchema.parse({
    needsSetup: true,
    projects: [],
    availablePlugins: mockSetupPlugins(),
    llmAvailable: false,
  });
}

/** One deterministic proposal for both front doors; LLM-shaped input is never trusted here. */
export function mockSetupProposal(request: SetupRequest): SetupProposal {
  const valid = setupRequestSchema.parse(request);
  const guided: SetupGuidedInput =
    valid.mode === 'guided'
      ? setupGuidedInputSchema.parse(valid.guided)
      : setupGuidedInputSchema.parse(valid.guided ?? {});
  const parsed = valid.mode === 'chat' ? parseChat(valid.text) : { name: '', root: '' };
  const name = (parsed.name || guided.name || 'fluid-coding').trim();
  const root = (parsed.root || guided.root || '~/dev/fluid-coding').trim();
  const languages = guided.languages.length
    ? guided.languages
    : languagesFromFiles(mockFilesFor(root));
  const knownIds = new Set(mockSetupPlugins().map((plugin) => plugin.id));
  const requested = guided.plugins.length
    ? guided.plugins
    : languages.map((language) => pluginIdForLanguage(language)).filter((id): id is string => !!id);
  const warnings: string[] = [];
  const choices: SetupPluginChoice[] = [];
  for (const id of requested) {
    if (!knownIds.has(id)) {
      warnings.push(`Plugin "${id}" is not in the registry and was skipped.`);
      continue;
    }
    choices.push({
      id,
      enabled: true,
      reason: id === 'fake-agent' ? 'Selected in setup; review its permissions.' : 'Detected by the local file scan.',
    });
  }
  const questions: string[] = [];
  if (valid.mode === 'chat') {
    questions.push(`Confirm that "${name}" at ${root} is the project you meant.`);
    if (root.startsWith('~')) {
      questions.push(`Does ${root} resolve to an existing directory on this machine?`);
    }
  }
  const repos: SetupRepoProposal[] = guided.repos.length
    ? guided.repos.map((repo) => ({ ...repo, languages }))
    : [{ repoKey: name, path: '.', languages }];
  return setupProposalSchema.parse({
    source: valid.mode === 'chat' ? 'mixed' : 'deterministic',
    project: { name, root },
    repos,
    plugins: choices,
    trust: guided.trust,
    taskProvider: guided.taskProvider,
    questions,
    warnings,
  });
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

export function mockSetupApply(request: SetupApplyRequest) {
  const valid = setupApplyRequestSchema.parse(request);
  const missing = missingPermissions(valid.proposal, valid.allowPermissions, mockSetupPlugins());
  if (missing.length) throw new Error(`Allow these permissions before applying: ${missing.join(', ')}`);
  const projectId =
    valid.proposal.project.name.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') ||
    'project';
  return setupApplyResultSchema.parse({ projectId, active: true, launchPath: '/' });
}

export function validateProposal(value: unknown): SetupProposal {
  return setupProposalSchema.parse(value);
}

export interface ProposalPatch {
  name?: string;
  root?: string;
  repos?: SetupRepoProposal[];
  plugins?: SetupPluginChoice[];
  trust?: SetupProposal['trust'];
  taskProvider?: SetupProposal['taskProvider'];
  questions?: string[];
  warnings?: string[];
}

/** Every user edit goes back through the contract before it can be applied. */
export function mergeProposal(base: SetupProposal, patch: ProposalPatch): SetupProposal {
  return setupProposalSchema.parse({
    ...base,
    ...(patch.name !== undefined || patch.root !== undefined
      ? {
          project: {
            name: patch.name ?? base.project.name,
            root: patch.root ?? base.project.root,
          },
        }
      : {}),
    ...(patch.repos !== undefined ? { repos: patch.repos } : {}),
    ...(patch.plugins !== undefined ? { plugins: patch.plugins } : {}),
    ...(patch.trust !== undefined ? { trust: patch.trust } : {}),
    ...(patch.taskProvider !== undefined ? { taskProvider: patch.taskProvider } : {}),
    ...(patch.questions !== undefined ? { questions: patch.questions } : {}),
    ...(patch.warnings !== undefined ? { warnings: patch.warnings } : {}),
  });
}

export function togglePlugin(
  proposal: SetupProposal,
  pluginId: string,
  knownIds?: readonly string[],
): SetupProposal {
  const current = setupProposalSchema.parse(proposal);
  if (knownIds && !knownIds.includes(pluginId)) {
    return setupProposalSchema.parse({
      ...current,
      warnings: [...current.warnings, `Unknown plugin "${pluginId}" was not changed.`],
    });
  }
  const exists = current.plugins.some((choice) => choice.id === pluginId);
  const plugins = exists
    ? current.plugins.map((choice) =>
        choice.id === pluginId ? { ...choice, enabled: !choice.enabled } : choice,
      )
    : [...current.plugins, { id: pluginId, enabled: true, reason: 'Enabled during review.' }];
  return setupProposalSchema.parse({ ...current, plugins });
}
