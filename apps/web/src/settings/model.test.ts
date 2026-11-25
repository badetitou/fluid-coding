import { describe, expect, it } from 'vitest';
import { generalSettingsViewSchema } from '@fluid-coding/contracts';
import { mockGeneralView } from '../lib/settingsMock';
import { applyPatchToView, buildGeneralPatch, nextSettingsTab } from './model';

describe('settings workspace model', () => {
  it('switches tabs with arrows, Home and End', () => {
    expect(nextSettingsTab('general', 'ArrowRight')).toBe('project');
    expect(nextSettingsTab('project', 'ArrowRight')).toBe('agents');
    expect(nextSettingsTab('general', 'ArrowLeft')).toBe('agents');
    expect(nextSettingsTab('project', 'End')).toBe('agents');
    expect(nextSettingsTab('project', 'Home')).toBe('general');
    expect(nextSettingsTab('general', 'Enter')).toBeNull();
  });

  it('builds a minimal patch with only explicit changes', () => {
    const view = mockGeneralView();
    expect(buildGeneralPatch(view, view.selected, {})).toEqual({});
    expect(buildGeneralPatch(view, 'codex', { claude: 'claude -p' })).toEqual({
      selected: 'codex',
    });
    expect(buildGeneralPatch(view, view.selected, { codex: 'codex --full-access' })).toEqual({
      commands: { codex: 'codex --full-access' },
    });
    expect(buildGeneralPatch(view, view.selected, {}, view.theme, 'right')).toEqual({
      railPosition: 'right',
    });
  });

  it('applies a saved patch to a view without touching state or storage', () => {
    const view = mockGeneralView();
    const patch = buildGeneralPatch(view, 'opencode', { opencode: 'opencode --print' });
    const next = generalSettingsViewSchema.parse(applyPatchToView(view, patch));
    expect(next.selected).toBe('opencode');
    expect(next.effectiveCommand).toBe('opencode --print');
    expect(next.providers.find((provider) => provider.id === 'opencode')?.source).toBe('override');
    expect(next.providers.find((provider) => provider.id === 'claude')?.source).toBe('default');
    expect(view.selected).toBe('claude');
  });
});
