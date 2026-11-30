import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import {
  createProjectRequestSchema,
  filePatchSchema,
  makeNamespacedKey,
  projectIndexSchema,
  projectManifestSchema,
  projectPatchSchema,
  projectSchema,
  repoKeyFromPath,
  splitNamespacedKey,
} from './index';

const fixtureDir = resolve(dirname(fileURLToPath(import.meta.url)), '../../../fixtures/contracts');
const load = (name: string): unknown =>
  JSON.parse(readFileSync(resolve(fixtureDir, name), 'utf8')) as unknown;

describe('project fixture', () => {
  it('matches the Rust drift fixture exactly', () => {
    const project = projectSchema.parse(load('project.json'));
    expect(project.version).toBe(1);
    expect(project.id).toBe('atlas');
    expect(project.name).toBe('Atlas workspace');
    expect(project.workspaceRoot).toBe('/work/atlas');
    expect(project.activeRepo).toBe('web');
    expect(project.repos.map((repo) => repo.key)).toEqual(['web', 'core']);
    expect(project.repos[0]?.remoteUrl).toBe('https://example.com/atlas/web.git');
    expect(project.settings.defaultTrust).toBe('edit');
    expect(project.relations[0]).toMatchObject({
      fromRepo: 'web',
      toRepo: 'core',
      kind: 'dependency',
      evidence: 'package.json',
    });
  });

  it('also deserialises as a location-independent manifest', () => {
    const project = projectSchema.parse(load('project.json'));
    const manifest = projectManifestSchema.parse({
      version: project.version,
      id: project.id,
      name: project.name,
      repos: project.repos,
      settings: project.settings,
      relations: project.relations,
    });
    expect(manifest.repos).toHaveLength(2);
    expect(manifest.kind).toBe('local');
  });

  it('round-trips the shared pharo project with no local repo path', () => {
    const value = load('pharo-project.json');
    const project = projectSchema.parse(value);
    expect(project.kind).toBe('pharo');
    expect(project.repos[0]?.path).toBeUndefined();
    expect(project.repos[0]?.remoteUrl).toBe('https://github.com/badetitou/Model.git');
    expect(project.pharoConfig?.command).toEqual([
      'npx',
      '--yes',
      '@evref-bl/plexus',
      'mcp',
      '--project',
      '.',
    ]);
    expect(JSON.parse(JSON.stringify(project))).toEqual(value);
    expect(projectManifestSchema.parse(value).kind).toBe('pharo');
  });

  it('requires a path for local repos and a remote URL for pharo repos', () => {
    const local = {
      id: 'atlas',
      name: 'Atlas',
      workspaceRoot: '/work/atlas',
      repos: [{ key: 'web' }],
      activeRepo: 'web',
    };
    expect(projectSchema.safeParse(local).success).toBe(false);
    expect(
      projectSchema.safeParse({ ...local, repos: [{ key: 'web', path: '.', remoteUrl: 'nope' }] })
        .success,
    ).toBe(false);
    expect(
      projectSchema.safeParse({
        ...local,
        kind: 'pharo',
        activeRepo: 'model',
        repos: [{ key: 'model', remoteUrl: 'https://github.com/badetitou/Model.git' }],
      }).success,
    ).toBe(true);
    expect(
      projectSchema.safeParse({
        ...local,
        kind: 'pharo',
        activeRepo: 'model',
        repos: [{ key: 'model' }],
      }).success,
    ).toBe(false);
  });
});

describe('project validation', () => {
  it('rejects blank ids, absolute repo paths and traversal', () => {
    const valid = {
      id: 'atlas',
      name: 'Atlas',
      workspaceRoot: '/work/atlas',
      repos: [{ key: 'web', path: 'apps/web' }],
      activeRepo: 'web',
    };
    expect(projectSchema.safeParse({ ...valid, id: ' ' }).success).toBe(false);
    expect(projectSchema.safeParse({ ...valid, repos: [{ key: 'web', path: '/tmp' }] }).success).toBe(
      false,
    );
    expect(
      projectSchema.safeParse({ ...valid, repos: [{ key: 'web', path: '../outside' }] }).success,
    ).toBe(false);
    expect(projectSchema.safeParse({ ...valid, activeRepo: 'missing' }).success).toBe(false);
    expect(
      projectSchema.safeParse({
        ...valid,
        repos: [
          { key: 'web', path: 'apps/web' },
          { key: 'web', path: 'other' },
        ],
      }).success,
    ).toBe(false);
  });

  it('applies wire defaults for settings and repo fields', () => {
    const parsed = projectSchema.parse({
      id: 'single',
      name: 'Single',
      workspaceRoot: '/work/single',
      repos: [{ key: 'main', path: '.' }],
      activeRepo: 'main',
    });
    expect(parsed.settings.defaultTrust).toBe('propose');
    expect(parsed.repos[0]?.trusted).toBe(true);
    expect(parsed.repos[0]?.languages).toEqual([]);
    expect(parsed.relations).toEqual([]);
  });

  it('parses the additive project routes', () => {
    expect(
      createProjectRequestSchema.parse({
        id: 'atlas',
        name: 'Atlas',
        root: '/work/atlas',
        repos: [{ key: 'core', path: 'crates/core' }],
      }).settings.defaultTrust,
    ).toBe('propose');
    expect(projectPatchSchema.parse({ activeRepo: 'core' }).activeRepo).toBe('core');
    expect(
      projectIndexSchema.parse({ projects: [{ id: 'atlas', name: 'Atlas', root: '/work/atlas' }], activeId: 'atlas' })
        .version,
    ).toBe(1);
    expect(
      projectIndexSchema.safeParse({
        projects: [{ id: 'atlas', name: 'Atlas', root: '/work/atlas' }],
        activeId: 'missing',
      }).success,
    ).toBe(false);
  });
});

describe('project patch contract', () => {
  it('mirrors the Rust ProjectPatch fields and keeps every settings field', () => {
    const patch = projectPatchSchema.parse({
      name: 'Atlas workspace',
      activeRepo: 'core',
      repos: [
        { key: 'web', path: 'apps/web' },
        { key: 'core', path: 'crates/core' },
      ],
      settings: {
        defaultTrust: 'auto',
        plugins: ['typescript-native'],
        tags: ['core', 'frontend'],
        taskProviders: ['local', 'github'],
      },
      relations: [
        {
          fromRepo: 'web',
          toRepo: 'core',
          kind: 'dependency',
          target: '@atlas/core',
          evidence: 'package.json',
        },
      ],
      unknown: true,
    });
    expect(patch).toEqual({
      name: 'Atlas workspace',
      activeRepo: 'core',
      repos: patch.repos,
      settings: {
        defaultTrust: 'auto',
        plugins: ['typescript-native'],
        tags: ['core', 'frontend'],
        taskProviders: ['local', 'github'],
      },
      relations: patch.relations,
    });
    expect(projectPatchSchema.parse({ settings: {} }).settings).toEqual({
      defaultTrust: 'propose',
      plugins: [],
      tags: [],
      taskProviders: [],
    });
  });

  it('rejects invalid trust, repo paths and repo keys before a PATCH is sent', () => {
    expect(projectPatchSchema.safeParse({ settings: { defaultTrust: 'read-only' } }).success).toBe(
      false,
    );
    expect(
      projectPatchSchema.safeParse({ repos: [{ key: 'web', path: '../outside' }] }).success,
    ).toBe(false);
    expect(projectPatchSchema.safeParse({ activeRepo: 'Bad Key' }).success).toBe(false);
    expect(projectPatchSchema.safeParse({ repos: [] }).success).toBe(false);
  });
});

describe('namespacing helpers', () => {
  it('keeps provider keys local and prefixes at project level', () => {
    expect(makeNamespacedKey('core', 'src/lib.rs#run')).toBe('core::src/lib.rs#run');
    expect(splitNamespacedKey('core::src/lib.rs#run')).toEqual({
      repoKey: 'core',
      localKey: 'src/lib.rs#run',
    });
    expect(splitNamespacedKey('Bad::key')).toBeNull();
    expect(() => makeNamespacedKey('core', 'a::b')).toThrow();
  });

  it('derives stable keys from paths like the Rust core', () => {
    expect(repoKeyFromPath('apps/./Web UI')).toBe('apps-web-ui');
    expect(repoKeyFromPath('')).toBe('repo');
  });
});

describe('repo-scoped patches', () => {
  it('defaults repo to absent and validates explicit repo keys', () => {
    const patch = filePatchSchema.parse({ path: 'src/a.ts', hunks: [] });
    expect(patch.repo).toBeUndefined();
    expect(filePatchSchema.parse({ path: 'lib/b.rs', repo: 'core' }).repo).toBe('core');
    expect(filePatchSchema.safeParse({ path: 'lib/b.rs', repo: 'Core' }).success).toBe(false);
  });
});
