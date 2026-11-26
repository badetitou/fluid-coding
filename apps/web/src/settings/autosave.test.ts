import { describe, expect, it } from 'vitest';
import { mockGeneralView } from '../lib/settingsMock';
import { changeGeneralSettings, initialGeneralState, pendingView } from './autosave';

describe('general settings autosave', () => {
  it('shows provider, theme and rail edits before the server confirms them', () => {
    const state = initialGeneralState(mockGeneralView());
    const provider = changeGeneralSettings(state, { kind: 'select', id: 'codex' });
    expect(provider.view.selected).toBe('codex');
    expect(provider.view.effectiveCommand).toBe('codex exec --json');
    expect(provider.patch).toEqual({ selected: 'codex' });
    expect(state.view.selected).toBe('claude');

    const themed = changeGeneralSettings(provider.state, { kind: 'theme', id: 'badetitou-light' });
    expect(themed.view.theme).toBe('badetitou-light');
    // Pending edits stay in every patch, so a coalesced write cannot lose one.
    expect(themed.patch).toEqual({ selected: 'codex', theme: 'badetitou-light' });

    const rail = changeGeneralSettings(themed.state, { kind: 'rail', position: 'right' });
    expect(rail.view.railPosition).toBe('right');
    expect(rail.patch.railPosition).toBe('right');
  });

  it('applies command and trace edits to the view shown by the UI', () => {
    const state = initialGeneralState(mockGeneralView());
    const command = changeGeneralSettings(state, {
      kind: 'command',
      id: 'ollama',
      command: 'ollama run qwen2.5-coder:7b',
    });
    expect(command.view.providers.find((provider) => provider.id === 'ollama')?.command).toBe(
      'ollama run qwen2.5-coder:7b',
    );
    expect(command.state.drafts.ollama).toBe('ollama run qwen2.5-coder:7b');

    const traced = changeGeneralSettings(command.state, {
      kind: 'tracing',
      patch: { captureGenAiContent: true },
    });
    expect(traced.view.captureGenAiContent).toBe(true);
    expect(traced.patch.captureGenAiContent).toBe(true);
    expect(pendingView(traced.state).selected).toBe('claude');
  });

  it('keeps an empty command as a local edit without writing an invalid patch', () => {
    const state = initialGeneralState(mockGeneralView());
    const empty = changeGeneralSettings(state, { kind: 'command', id: 'claude', command: '' });
    expect(empty.state.drafts.claude).toBe('');
    expect(empty.patch).toEqual({});
    expect(empty.view.effectiveCommand).toBe('claude -p --output-format json');
  });
});
