import { describe, expect, it } from 'vitest';
import {
  languagesFromFiles,
  mergeProposal,
  missingPermissions,
  mockSetupApply,
  mockSetupPlugins,
  mockSetupProposal,
  parseChat,
  requiredPermissions,
  togglePlugin,
  validateProposal,
} from './setup';

const guidedProposal = () =>
  mockSetupProposal({
    mode: 'guided',
    guided: {
      name: 'fluid',
      root: '~/dev/fluid',
      kind: 'local',
      repos: [{ repoKey: 'fluid', path: '.' }],
      languages: [],
      plugins: [],
      trust: 'propose',
      taskProvider: 'local',
    },
  });

describe('deterministic setup helpers', () => {
  it('detects languages from a file list', () => {
    expect(
      languagesFromFiles(['package.json', 'tsconfig.json', 'src/main.ts', 'pom.xml', 'src/A.tonel']),
    ).toEqual(['java', 'pharo', 'typescript']);
  });

  it('extracts a project name and path from untrusted chat text', () => {
    expect(parseChat('I want to work on project X at ~/dev/x.')).toEqual({
      name: 'X',
      root: '~/dev/x',
      remoteUrl: '',
      invalidRemoteUrl: '',
      kind: 'local',
    });
  });

  it('never turns a remote URL into a local path', () => {
    const hints = parseChat('Set up https://github.com/badetitou/Model.git as a Pharo project');
    expect(hints).toEqual({
      name: '',
      root: '',
      remoteUrl: 'https://github.com/badetitou/Model.git',
      invalidRemoteUrl: '',
      kind: 'pharo',
    });
    const invalid = parseChat('Use https://github.com/only-owner');
    expect(invalid.remoteUrl).toBe('');
    expect(invalid.invalidRemoteUrl).toBe('https://github.com/only-owner');
    expect(invalid.root).toBe('');
  });

  it('produces the same proposal for the same request', () => {
    const request = {
      mode: 'chat' as const,
      text: 'I want to work on project X at ~/dev/x',
    };
    expect(mockSetupProposal(request)).toEqual(mockSetupProposal(request));
    const proposal = mockSetupProposal(request);
    expect(proposal.project).toEqual({ name: 'X', root: '~/dev/x' });
    expect(proposal.source).toBe('mixed');
    expect(proposal.repos[0]?.languages).toContain('typescript');
    expect(proposal.plugins[0]).toMatchObject({ id: 'ts-static', enabled: true });
    expect(proposal.questions.length).toBeGreaterThan(0);
  });

  it('proposes a remote Pharo project from chat without scanning a checkout', () => {
    const proposal = mockSetupProposal({
      mode: 'chat',
      text: 'Set up https://github.com/badetitou/Model.git as a Pharo project',
    });
    expect(proposal.kind).toBe('pharo');
    expect(proposal.taskProvider).toBe('github');
    expect(proposal.project.root).toBe('~/.fluid-coding/projects/model');
    expect(proposal.repos[0]).toMatchObject({
      remoteUrl: 'https://github.com/badetitou/Model.git',
    });
    expect(proposal.repos[0]?.path).toBeUndefined();
    expect(proposal.plugins[0]).toMatchObject({ id: 'pharo-live', enabled: true });
    expect(proposal.permissions).toEqual(['network:out', 'process:spawn']);
  });

  it('keeps guided proposals deterministic with the registry plugin ids', () => {
    const proposal = guidedProposal();
    expect(proposal.source).toBe('deterministic');
    expect(proposal.plugins.map((choice) => choice.id)).toEqual(['ts-static']);
    expect(proposal.plugins[0]?.reason).not.toBe('');
  });
});

describe('proposal edits', () => {
  it('merges user edits and preserves the rest of the proposal', () => {
    const base = guidedProposal();
    const repos = [{ repoKey: 'api', path: 'services/api', languages: ['java'] }];
    const updated = mergeProposal(base, {
      name: 'renamed',
      root: '/dev/renamed',
      repos,
      trust: 'edit',
      taskProvider: 'gitlab',
    });
    expect(updated.project).toEqual({ name: 'renamed', root: '/dev/renamed' });
    expect(updated.repos).toEqual(repos);
    expect(updated.trust).toBe('edit');
    expect(updated.taskProvider).toBe('gitlab');
    expect(updated.warnings).toEqual(base.warnings);
  });

  it('rejects edits that would break the contract', () => {
    expect(() => mergeProposal(guidedProposal(), { repos: [] })).toThrow();
    expect(() => mergeProposal(guidedProposal(), { name: '   ' })).toThrow();
  });

  it('toggles an existing plugin, adds a new one and warns on unknown ids', () => {
    const base = guidedProposal();
    const off = togglePlugin(base, 'ts-static');
    expect(off.plugins[0]?.enabled).toBe(false);
    expect(base.plugins[0]?.enabled).toBe(true);
    const added = togglePlugin(off, 'fake-agent');
    expect(added.plugins).toHaveLength(2);
    expect(added.plugins[1]).toMatchObject({ id: 'fake-agent', enabled: true });
    const knownIds = mockSetupPlugins().map((plugin) => plugin.id);
    const unknown = togglePlugin(base, 'hallucinated-plugin', knownIds);
    expect(unknown.warnings.at(-1)).toContain('hallucinated-plugin');
    expect(unknown.plugins).toEqual(base.plugins);
  });
});

describe('validating LLM-shaped input', () => {
  it('accepts a valid proposal', () => {
    expect(validateProposal(guidedProposal()).project.name).toBe('fluid');
  });

  it.each([
    ['no repos', { ...guidedProposal(), repos: [] }],
    ['blank project name', { ...guidedProposal(), project: { name: '  ', root: '/tmp' } }],
    ['unknown source', { ...guidedProposal(), source: 'llm-guess' }],
    ['hallucinated plugin id', { ...guidedProposal(), plugins: [{ id: '', enabled: true, reason: '' }] }],
    ['warnings not a list', { ...guidedProposal(), warnings: 'be careful' }],
  ])('rejects %s', (_label, value) => {
    expect(() => validateProposal(value)).toThrow();
  });
});

describe('explicit permissions', () => {
  it('uses the permissions declared by the remote proposal', () => {
    const remote = mockSetupProposal({
      mode: 'guided',
      guided: {
        name: 'Model',
        root: '~/.fluid-coding/projects/model',
        kind: 'pharo',
        pharoConfig: { mode: 'plexus', command: ['npx', '@evref-bl/plexus'], project: '.' },
        repos: [{ repoKey: 'model', remoteUrl: 'https://github.com/badetitou/Model.git' }],
        languages: ['pharo'],
        plugins: [],
        trust: 'propose',
        taskProvider: 'github',
      },
    });
    expect(requiredPermissions(remote, mockSetupPlugins())).toEqual([
      'network:out',
      'process:spawn',
    ]);
    expect(missingPermissions(remote, ['network:out'], mockSetupPlugins())).toEqual([
      'process:spawn',
    ]);
    const disabled = togglePlugin(
      remote,
      'pharo-live',
      mockSetupPlugins().map((plugin) => plugin.id),
      mockSetupPlugins(),
    );
    expect(disabled.permissions).toEqual([]);
  });

  it('requires a separate checkbox for sensitive plugin permissions', () => {
    const base = mergeProposal(guidedProposal(), {
      plugins: [{ id: 'fake-agent', enabled: true, reason: 'chosen' }],
    });
    expect(requiredPermissions(base, mockSetupPlugins())).toEqual(['workspace:write']);
    expect(missingPermissions(base, [], mockSetupPlugins())).toEqual(['workspace:write']);
    expect(missingPermissions(base, ['workspace:write'], mockSetupPlugins())).toEqual([]);
    expect(() => mockSetupApply({ proposal: base, allowPermissions: [] })).toThrow();
    expect(
      mockSetupApply({ proposal: base, allowPermissions: ['workspace:write'] }).projectId,
    ).toBe('fluid');
  });
});
