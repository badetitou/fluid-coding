import { projectSettingsViewSchema } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import {
  changeDraft,
  draftFromView,
  fromText,
  isDirty,
  patchFromView,
  toText,
} from './projectModel';

const view = projectSettingsViewSchema.parse({
  configured: true,
  id: 'atlas',
  name: 'Atlas',
  root: '/work/atlas',
  repos: [],
  defaultTrust: 'propose',
  plugins: ['ts-static', 'rust-static'],
  tags: ['core', 'frontend'],
  taskProviders: ['local', 'github'],
  dataSource: 'real',
  warnings: [],
});

describe('project settings model', () => {
  it('derives a clean draft from the view', () => {
    const draft = draftFromView(view);
    expect(draft).toEqual({
      defaultTrust: 'propose',
      plugins: 'ts-static, rust-static',
      taskProviders: 'local, github',
    });
    expect(isDirty(view, draft)).toBe(false);
  });

  it('normalises comma-separated lists and keeps tags in the PATCH', () => {
    const draft = changeDraft(draftFromView(view), {
      kind: 'plugins',
      value: ' ts-static, rust-static, , ts-static ',
    });
    expect(fromText(draft.plugins)).toEqual(['ts-static', 'rust-static']);
    expect(toText([])).toBe('');
    expect(patchFromView(view, draft)).toEqual({
      settings: {
        defaultTrust: 'propose',
        plugins: ['ts-static', 'rust-static'],
        tags: ['core', 'frontend'],
        taskProviders: ['local', 'github'],
      },
    });
  });

  it('tracks edits to trust and task providers as dirty', () => {
    let draft = changeDraft(draftFromView(view), { kind: 'trust', value: 'edit' });
    draft = changeDraft(draft, { kind: 'taskProviders', value: 'local' });
    expect(isDirty(view, draft)).toBe(true);
    expect(patchFromView(view, draft).settings).toMatchObject({
      defaultTrust: 'edit',
      taskProviders: ['local'],
    });
    const savedView = { ...view, defaultTrust: 'edit' as const, taskProviders: ['local'] };
    expect(isDirty(savedView, draftFromView(savedView))).toBe(false);
  });
});
