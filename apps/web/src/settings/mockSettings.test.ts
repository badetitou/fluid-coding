import { describe, expect, it } from 'vitest';
import { settingsApi } from '../api/settings';

describe('settings mock seam', () => {
  it('applies an explicit save patch to the mock view and keeps it on reload', async () => {
    const before = await settingsApi.general();
    expect(before.selected).toBe('claude');

    const saved = await settingsApi.patchGeneral({
      selected: 'codex',
      commands: { opencode: 'opencode --print' },
    });
    expect(saved.selected).toBe('codex');
    expect(saved.effectiveCommand).toBe('codex exec --json');
    expect(saved.providers.find((provider) => provider.id === 'opencode')?.command).toBe(
      'opencode --print',
    );
    expect(saved.providers.find((provider) => provider.id === 'opencode')?.source).toBe('override');

    const reloaded = await settingsApi.general();
    expect(reloaded.selected).toBe('codex');
    expect(reloaded.providers.find((provider) => provider.id === 'claude')?.detected).toBe(true);
  });

  it('exposes the mock project view', async () => {
    const project = await settingsApi.project();
    expect(project.configured).toBe(true);
    expect(project.dataSource).toBe('demo');
  });
});
