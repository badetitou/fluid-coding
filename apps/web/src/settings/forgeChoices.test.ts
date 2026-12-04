import { describe, expect, it } from 'vitest';
import { forgeProviderViewSchema, type ForgeProviderView } from '@fluid-coding/contracts';
import {
  applyForgePatch,
  forgeOptions,
  forgePickerRows,
  forgePluginPatch,
} from './forgeChoices';

const github: ForgeProviderView = forgeProviderViewSchema.parse({
  provider: 'github',
  selected: 'forge:github',
  plugins: [
    { id: 'forge:github', label: 'GitHub' },
    { id: 'refforge', label: 'Ref forge' },
  ],
});
const gitlab: ForgeProviderView = forgeProviderViewSchema.parse({
  provider: 'gitlab',
  selected: 'forge:gitlab',
  plugins: [{ id: 'forge:gitlab', label: 'GitLab' }],
});

describe('forge plugin choices', () => {
  it('shows a picker only for a provider that more than one plugin serves', () => {
    expect(forgePickerRows([github, gitlab]).map((row) => row.provider)).toEqual(['github']);
    expect(forgePickerRows([gitlab])).toEqual([]);
  });

  it('keeps a provider whose chosen plugin is gone so the user can leave it', () => {
    const gone = { ...gitlab, selected: 'gone', error: 'gone is not installed' };
    expect(forgePickerRows([gone])).toEqual([gone]);
    expect(forgeOptions(gone)[0]).toEqual({ id: 'gone', label: 'gone (not available)' });
    expect(forgeOptions(github).map((option) => option.id)).toEqual(['forge:github', 'refforge']);
  });

  it('writes the built-in as a cleared choice and another plugin by id', () => {
    expect(forgePluginPatch('github', 'refforge')).toEqual({ forgePlugins: { github: 'refforge' } });
    expect(forgePluginPatch('github', 'forge:github')).toEqual({ forgePlugins: { github: null } });
  });

  it('applies a patch to the view for the mock seam', () => {
    const chosen = applyForgePatch([github, gitlab], forgePluginPatch('github', 'refforge'));
    expect(chosen.map((row) => row.selected)).toEqual(['refforge', 'forge:gitlab']);
    const back = applyForgePatch(chosen, forgePluginPatch('github', 'forge:github'));
    expect(back[0]?.selected).toBe('forge:github');
    expect(applyForgePatch([github], {})).toEqual([github]);
  });
});
