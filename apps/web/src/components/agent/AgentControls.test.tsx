import { isValidElement, type ReactElement, type ReactNode } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import { generalSettingsViewSchema } from '@fluid-coding/contracts';
import { mockGeneralView } from '../../lib/settingsMock';
import { AgentControls, type AgentControlsState } from './AgentControls';

interface SelectProps {
  'aria-label'?: string;
  children?: ReactNode;
  onChange?: (event: { target: { value: string } }) => void;
}

/** Finds a rendered select by its aria-label, so a test can fire the change the browser would. */
function findSelect(node: ReactNode, label: string): ReactElement<SelectProps> | null {
  if (Array.isArray(node)) {
    for (const child of node) {
      const found = findSelect(child, label);
      if (found) return found;
    }
    return null;
  }
  if (!isValidElement<SelectProps>(node)) return null;
  if (node.props['aria-label'] === label) return node;
  return findSelect(node.props.children, label);
}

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

  it('lists the Claude models next to default, which stays the initial choice', () => {
    const markup = render(mockGeneralView());
    expect(markup).not.toMatch(/aria-label="Model"[^>]*disabled/);
    for (const model of ['opus', 'sonnet', 'haiku']) {
      expect(markup).toContain(`value="${model}"`);
    }
    expect(markup).toMatch(/<option value="" selected="">default<\/option>/);
    expect(markup).not.toMatch(/<option value="opus" selected/);
  });

  it('shows the discovered models only for the selected provider', () => {
    const view = mockGeneralView();
    const codex = generalSettingsViewSchema.parse({ ...view, selected: 'codex', effectiveCommand: 'codex exec --json' });
    expect(render(codex)).toMatch(/aria-label="Model"[^>]*disabled/);
    expect(render(codex)).toContain('>default</option>');

    const ollama = generalSettingsViewSchema.parse({
      ...view,
      selected: 'ollama',
      effectiveCommand: 'ollama run qwen2.5-coder:7b',
    });
    const markup = render(ollama);
    expect(markup).not.toMatch(/aria-label="Model"[^>]*disabled/);
    expect(markup).toContain('value="llama3:latest"');
    expect(markup).toContain('value="qwen2.5-coder:7b"');
    expect(markup).not.toContain('value="opus"');
  });

  it('selects the model named by the saved command, and default when none is named', () => {
    const view = mockGeneralView();
    const sonnet = generalSettingsViewSchema.parse({
      ...view,
      providers: view.providers.map((provider) =>
        provider.id === 'claude'
          ? { ...provider, command: 'claude -p --output-format json --model sonnet', source: 'override' }
          : provider,
      ),
      effectiveCommand: 'claude -p --output-format json --model sonnet',
    });
    expect(render(sonnet)).toMatch(/<option value="sonnet" selected="">sonnet<\/option>/);
    expect(render(sonnet)).not.toMatch(/<option value="" selected="">/);
  });

  it('sends the chosen model, and default clears it, through the model select', () => {
    const view = mockGeneralView();
    const onModel = vi.fn();
    const state: AgentControlsState = {
      trust: 'propose', settings: view, files: 0, busy: false, canSend: true,
      contextOpen: false, settingsOpen: false,
    };
    const tree = AgentControls({
      state,
      actions: { onTrust: () => undefined, onProvider: () => undefined, onModel,
        onToggleContext: () => undefined, onToggleSettings: () => undefined, onRun: () => undefined },
    });
    const select = findSelect(tree, 'Model');
    expect(select).not.toBeNull();
    select?.props.onChange?.({ target: { value: 'sonnet' } });
    select?.props.onChange?.({ target: { value: '' } });
    expect(onModel.mock.calls).toEqual([['sonnet'], ['']]);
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
