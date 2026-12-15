import { describe, expect, it } from 'vitest';
import { mockGeneralView } from '../lib/settingsMock';
import { changeGeneralSettings, initialGeneralState, pendingView } from './autosave';

describe('general settings autosave', () => {
  it('shows provider, theme and rail edits before the server confirms them', () => {
    const state = initialGeneralState(mockGeneralView());
    const provider = changeGeneralSettings(state, { kind: 'select', id: 'codex' });
    expect(provider.view.selected).toBe('codex');
    expect(provider.view.effectiveCommand).toBe('codex-acp');
    expect(provider.view.defaultAgent).toBe('codex');
    expect(provider.patch).toEqual({ defaultAgent: 'codex' });
    expect(state.view.selected).toBe('claude');

    const themed = changeGeneralSettings(provider.state, { kind: 'theme', id: 'badetitou-light' });
    expect(themed.view.theme).toBe('badetitou-light');
    // Pending edits stay in every patch, so a coalesced write cannot lose one.
    expect(themed.patch).toEqual({ defaultAgent: 'codex', theme: 'badetitou-light' });

    const rail = changeGeneralSettings(themed.state, { kind: 'rail', position: 'right' });
    expect(rail.view.railPosition).toBe('right');
    expect(rail.patch.railPosition).toBe('right');
  });

  it('applies command and trace edits to the view shown by the UI', () => {
    const state = initialGeneralState(mockGeneralView());
    const command = changeGeneralSettings(state, {
      kind: 'command',
      id: 'dsh',
      command: 'dsh --profile acp --verbose',
    });
    expect(command.view.providers.find((provider) => provider.id === 'dsh')?.command).toBe(
      'dsh --profile acp --verbose',
    );
    expect(command.state.drafts.dsh).toBe('dsh --profile acp --verbose');

    const traced = changeGeneralSettings(command.state, {
      kind: 'tracing',
      patch: { captureContent: ['results'] },
    });
    expect(traced.view.captureContent).toEqual(['results']);
    expect(traced.patch.captureContent).toEqual(['results']);
    expect(pendingView(traced.state).selected).toBe('claude');
  });

  it('keeps an empty command as a local edit without writing an invalid patch', () => {
    const state = initialGeneralState(mockGeneralView());
    const empty = changeGeneralSettings(state, { kind: 'command', id: 'claude', command: '' });
    expect(empty.state.drafts.claude).toBe('');
    expect(empty.patch).toEqual({});
    expect(empty.view.effectiveCommand).toBe('claude-agent-acp');
  });
});
