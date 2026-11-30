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
import { languagesFromFiles, missingPermissions, parseChat } from './setupCore';
import { remoteProposal } from './setupRemote';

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
    { id: 'pharo-live', label: 'Pharo live provider (PLexus)', kind: 'language', version: '1.0.0', capabilities: ['tests', 'eval', 'images', 'writes'], permissions: ['network:out', 'process:spawn'] },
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
  const parsed = valid.mode === 'chat' ? parseChat(valid.text) : { name: '', root: '', remoteUrl: '', invalidRemoteUrl: '', kind: 'local' as const };
  if (parsed.remoteUrl) return remoteProposal(parsed.remoteUrl, parsed.name || guided.name);
  const guidedRemote = guided.kind === 'pharo'
    ? guided.repos.find((repo) => repo.remoteUrl?.trim())?.remoteUrl ?? ''
    : '';
  if (guidedRemote) return remoteProposal(guidedRemote, guided.name);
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

export function mockSetupApply(request: SetupApplyRequest) {
  const valid = setupApplyRequestSchema.parse(request);
  const missing = missingPermissions(valid.proposal, valid.allowPermissions, mockSetupPlugins());
  if (missing.length) throw new Error(`Allow these permissions before applying: ${missing.join(', ')}`);
  const projectId =
    valid.proposal.project.name.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') ||
    'project';
  return setupApplyResultSchema.parse({ projectId, active: true, launchPath: '/' });
}
