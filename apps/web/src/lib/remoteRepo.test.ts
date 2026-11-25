import { describe, expect, it } from 'vitest';
import { forgeRepoLink } from './remoteRepo';

describe('forgeRepoLink', () => {
  it('accepts HTTPS and SSH GitHub remotes', () => {
    for (const remote of [
      'https://github.com/badetitou/Model.git',
      'git@github.com:badetitou/Model.git',
      'ssh://git@github.com/badetitou/Model.git',
      'https://github.com/badetitou/Model.git/',
    ]) {
      expect(forgeRepoLink(remote)).toEqual({
        kind: 'github',
        label: 'GitHub',
        slug: 'badetitou/Model',
        url: 'https://github.com/badetitou/Model',
      });
    }
  });

  it('accepts GitLab remotes with nested groups and self-managed hosts', () => {
    expect(forgeRepoLink('https://gitlab.com/group/sub/project.git')).toEqual({
      kind: 'gitlab',
      label: 'GitLab',
      slug: 'group/sub/project',
      url: 'https://gitlab.com/group/sub/project',
    });
    expect(forgeRepoLink('git@gitlab.example.com:group/project.git')).toEqual({
      kind: 'gitlab',
      label: 'GitLab',
      slug: 'group/project',
      url: 'https://gitlab.example.com/group/project',
    });
  });

  it('never keeps embedded credentials in the link', () => {
    expect(forgeRepoLink('https://user:secret@github.com/badetitou/Model.git')?.url).toBe(
      'https://github.com/badetitou/Model',
    );
  });

  it('rejects unknown, malformed or unsafe remotes', () => {
    expect(forgeRepoLink(null)).toBeNull();
    expect(forgeRepoLink('')).toBeNull();
    expect(forgeRepoLink('https://example.com/owner')).toBeNull();
    expect(forgeRepoLink('/local/path')).toBeNull();
    expect(forgeRepoLink('https://github.com/owner/repo/extra')).toBeNull();
    expect(forgeRepoLink('https://github.com/owner/../repo')).toBeNull();
  });
});
