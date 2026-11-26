import { setupProposalSchema } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import {
  canCreate,
  classifyDetectError,
  deriveFolderPhase,
  folderNameFromPath,
  normalizeFolder,
  notFoundMessage,
  pathFromDrop,
  repoCountLabel,
  type FolderInput,
} from './setupFolder';

const proposal = setupProposalSchema.parse({
  source: 'deterministic',
  project: { name: 'demo', root: '/dev/demo' },
  repos: [
    { repoKey: 'web', path: 'apps/web', languages: ['typescript'] },
    { repoKey: 'core', path: 'crates/core', languages: ['rust', 'typescript'] },
  ],
});

const base: FolderInput = {
  folder: '/dev/demo',
  checked: '/dev/demo',
  busy: false,
  error: null,
  proposal,
};

describe('folder phase', () => {
  it('is idle before any detection or for a blank field', () => {
    expect(deriveFolderPhase({ ...base, checked: null, proposal: null })).toEqual({ kind: 'idle' });
    expect(deriveFolderPhase({ ...base, folder: '  ' })).toEqual({ kind: 'idle' });
  });

  it('reports detecting while busy', () => {
    expect(deriveFolderPhase({ ...base, busy: true })).toEqual({ kind: 'detecting' });
  });

  it('summarises a detected proposal', () => {
    expect(deriveFolderPhase({ ...base, folder: ' /dev/demo ' })).toEqual({
      kind: 'detected',
      name: 'demo',
      repoCount: 2,
      languages: ['rust', 'typescript'],
    });
  });

  it('drops the card once the field no longer matches the checked folder', () => {
    expect(deriveFolderPhase({ ...base, folder: '/dev/other' })).toEqual({ kind: 'idle' });
  });

  it('maps a missing folder to the fixed message and keeps other errors verbatim', () => {
    expect(deriveFolderPhase({ ...base, error: 'workspace root not found: /x' })).toEqual({
      kind: 'notFound',
      message: notFoundMessage,
    });
    expect(deriveFolderPhase({ ...base, error: 'permission denied' })).toEqual({
      kind: 'failed',
      message: 'permission denied',
    });
  });
});

describe('helpers', () => {
  it('derives a name from the last path segment', () => {
    expect(folderNameFromPath('/dev/my-project/')).toBe('my-project');
    expect(folderNameFromPath('C:\\code\\app')).toBe('app');
    expect(folderNameFromPath('  ')).toBe('project');
  });

  it('classifies errors', () => {
    expect(classifyDetectError('No such file or directory')).toBe('notFound');
    expect(classifyDetectError('root `/x` is not a safe local path')).toBe('notFound');
    expect(classifyDetectError('boom')).toBe('failed');
  });

  it('gates Create on detection, permissions and applying', () => {
    const detected = deriveFolderPhase(base);
    expect(canCreate(detected, 0, false)).toBe(true);
    expect(canCreate(detected, 1, false)).toBe(false);
    expect(canCreate(detected, 0, true)).toBe(false);
    expect(canCreate({ kind: 'idle' }, 0, false)).toBe(false);
  });

  it('normalises pasted text like a drop', () => {
    expect(normalizeFolder('  "/dev/my app"  ')).toBe('/dev/my app');
    expect(normalizeFolder("'~/dev/x'")).toBe('~/dev/x');
    expect(normalizeFolder('file:///dev/x')).toBe('/dev/x');
    expect(normalizeFolder('file://C:/code/app')).toBe('C:/code/app');
    expect(normalizeFolder('file:///C:/code/app')).toBe('C:/code/app');
    expect(normalizeFolder('file://localhost/dev/x')).toBe('/dev/x');
  });

  it('reads dropped paths and file URIs', () => {
    expect(pathFromDrop('/dev/demo')).toBe('/dev/demo');
    expect(pathFromDrop('# note\nfile:///dev/my%20app\n')).toBe('/dev/my app');
    expect(pathFromDrop('')).toBe('');
  });

  it('pluralises repositories', () => {
    expect(repoCountLabel(1)).toBe('1 repository');
    expect(repoCountLabel(3)).toBe('3 repositories');
  });
});
