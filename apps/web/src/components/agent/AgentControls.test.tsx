import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { generalSettingsViewSchema } from '@fluid-coding/contracts';
import { mockGeneralView } from '../../lib/settingsMock';
import { AgentControls, type AgentControlsState } from './AgentControls';

function render(settings: AgentControlsState['settings']) {
  const state: AgentControlsState = {
    trust: 'propose', settings, files: 12, busy: false, canSend: true,
    contextOpen: false, settingsOpen: false,
  };
  return renderToStaticMarkup(
    <AgentControls state={state}
      actions={{ onTrust: () => undefined, onProvider: () => undefined, onModel: () => undefined,
        onToggleContext: () => undefined, onToggleSettings: () => undefined, onRun: () => undefined }} />,
  );
}

describe('agent controls', () => {
  it('offers the three implemented trust modes and each provider as compact selects', () => {
    const markup = render(mockGeneralView());
    expect(markup).toContain('class="composer-chip composer-chip-select" data-kind="mode"');
    expect(markup).toContain('aria-label="Agent mode"');
    for (const mode of ['propose', 'edit', 'auto']) {
      expect(markup).toContain(`value="${mode}"`);
    }
    expect(markup).toContain('aria-label="LLM provider"');
    for (const id of ['opencode', 'codex', 'claude', 'copilot', 'ollama']) {
      expect(markup).toContain(`value="${id}"`);
    }
    expect(markup).not.toContain('role="tablist"');
  });

  it('shows the discovered models only for the selected provider', () => {
    const view = mockGeneralView();
    expect(render(view)).toMatch(/aria-label="Model"[^>]*disabled/);
    expect(render(view)).toContain('>default</option>');

    const ollama = generalSettingsViewSchema.parse({
      ...view,
      selected: 'ollama',
      effectiveCommand: 'ollama run qwen2.5-coder:7b',
    });
    const markup = render(ollama);
    expect(markup).not.toMatch(/aria-label="Model"[^>]*disabled/);
    expect(markup).toContain('value="llama3:latest"');
    expect(markup).toContain('value="qwen2.5-coder:7b"');
  });

  it('does not offer a provider while settings are loading', () => {
    const markup = render(null);
    expect(markup).toMatch(/aria-label="LLM provider"[^>]*disabled/);
    expect(markup).toContain('>loading…</option>');
  });

  it('shows the intake hint and disables the chips the intake cannot use', () => {
    const markup = renderToStaticMarkup(
      <AgentControls
        state={{ trust: 'propose', settings: mockGeneralView(), files: 12, busy: false, canSend: true,
          contextOpen: false, settingsOpen: false, status: 'Creates in demo · ⌘ Enter',
          trustDisabled: true, contextDisabled: true, sendTitle: 'Send · Creates in demo · ⌘ Enter' }}
        actions={{ onTrust: () => undefined, onProvider: () => undefined, onModel: () => undefined,
          onToggleContext: () => undefined, onToggleSettings: () => undefined, onRun: () => undefined }}
      />,
    );
    expect(markup).toContain('class="composer-chip composer-chip-status">Creates in demo · ⌘ Enter');
    expect(markup).toMatch(/aria-label="Agent mode"[^>]*disabled/);
    expect(markup).toMatch(/aria-label="Workspace context"[^>]*disabled/);
    expect(markup).toContain('title="Intake always proposes a draft for your review"');
    expect(markup).toContain('title="Send · Creates in demo · ⌘ Enter"');
  });
  it('replaces Send with a Stop button while a run is busy, and only where stopping is offered', () => {
    const busy = (onStop?: () => void) => renderToStaticMarkup(
      <AgentControls
        state={{ trust: 'propose', settings: mockGeneralView(), files: 0, busy: true, canSend: true,
          contextOpen: false, settingsOpen: false }}
        actions={{ onTrust: () => undefined, onProvider: () => undefined, onModel: () => undefined,
          onToggleContext: () => undefined, onToggleSettings: () => undefined, onRun: () => undefined, onStop }} />,
    );
    const stopping = busy(() => undefined);
    expect(stopping).toContain('aria-label="Stop the running agent"');
    expect(stopping).not.toContain('aria-label="Send message"');
    const withoutStop = busy();
    expect(withoutStop).toContain('aria-label="Send message"');
    expect(withoutStop).not.toContain('Stop the running agent');
  });
});
