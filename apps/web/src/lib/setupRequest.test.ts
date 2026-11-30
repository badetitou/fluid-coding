import { describe, expect, it } from 'vitest';
import { setupGuidedInputSchema } from '@fluid-coding/contracts';
import { buildSetupRequest } from './setupRequest';

const guided = (over: Record<string, unknown> = {}) =>
  setupGuidedInputSchema.parse({ name: 'fluid', root: '~/dev/fluid', ...over });

describe('buildSetupRequest', () => {
  it('rejects a guided request without name or root', () => {
    const result = buildSetupRequest('guided', guided({ name: ' ' }), '');
    expect(result).toEqual({
      ok: false,
      message: 'Enter a project name and root path before proposing.',
    });
  });

  it('builds a guided request', () => {
    const result = buildSetupRequest('guided', guided(), '');
    expect(result.ok && result.request.mode).toBe('guided');
  });

  it('accepts a guided Pharo URL without a local root', () => {
    const result = buildSetupRequest(
      'guided',
      guided({
        name: '',
        root: '',
        kind: 'pharo',
        repos: [{ repoKey: 'model', remoteUrl: 'https://github.com/badetitou/Model.git' }],
        taskProvider: 'github',
      }),
      '',
    );
    expect(result.ok).toBe(true);
    if (result.ok && result.request.mode === 'guided') {
      expect(result.request.guided.kind).toBe('pharo');
      expect(result.request.guided.repos[0]?.remoteUrl).toBe(
        'https://github.com/badetitou/Model.git',
      );
    }
  });

  it('rejects a guided Pharo request without a remote URL', () => {
    expect(buildSetupRequest('guided', guided({ kind: 'pharo' }), '')).toEqual({
      ok: false,
      message: 'Enter a GitHub repository URL before proposing.',
    });
  });

  it('rejects empty chat text', () => {
    expect(buildSetupRequest('chat', guided(), '  ').ok).toBe(false);
  });

  it('keeps only name, root, trust and provider for local chat', () => {
    const result = buildSetupRequest('chat', guided({ languages: ['rust'] }), 'project x at /a');
    expect(result.ok).toBe(true);
    if (result.ok && result.request.mode === 'chat') {
      expect(result.request.guided?.languages).toEqual([]);
      expect(result.request.guided?.kind).toBe('local');
      expect(result.request.text).toBe('project x at /a');
    }
  });

  it('turns a chat URL into a pharo request with no local path', () => {
    const result = buildSetupRequest(
      'chat',
      guided(),
      'Set up https://github.com/badetitou/Model.git as a Pharo project',
    );
    expect(result.ok).toBe(true);
    if (result.ok && result.request.mode === 'chat') {
      const requestGuided = result.request.guided;
      expect(requestGuided?.kind).toBe('pharo');
      expect(requestGuided?.taskProvider).toBe('github');
      expect(requestGuided?.root).toBe('~/.fluid-coding/projects/model');
      expect(requestGuided?.repos[0]?.remoteUrl).toBe('https://github.com/badetitou/Model.git');
      expect(requestGuided?.repos[0]?.path).toBeUndefined();
    }
  });

  it('rejects a URL-looking chat token that is not a valid repository', () => {
    const result = buildSetupRequest('chat', guided(), 'Use https://github.com/only-owner');
    expect(result).toEqual({
      ok: false,
      message: 'Invalid repository URL: https://github.com/only-owner',
    });
  });
});
