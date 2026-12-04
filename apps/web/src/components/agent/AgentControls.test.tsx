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
    settings, files: 12, busy: false, canSend: true,
    contextOpen: false,
  };
  return renderToStaticMarkup(
    <AgentControls state={state}
      actions={{ onAgent: () => undefined, onModel: () => undefined,
        onToggleContext: () => undefined, onRun: () => undefined }} />,
  );
}

describe('agent controls', () => {
  it('offers each registry agent as a compact select, and no mode chip (the dock selector owns the mode)', () => {
    const markup = render(mockGeneralView());
    expect(markup).not.toContain('data-kind="mode"');
    expect(markup).not.toContain('aria-label="Agent mode"');
    expect(markup).toContain('aria-label="Agent"');
    for (const id of ['opencode', 'claude-code', 'codex']) {
      expect(markup).toContain(`value="${id}"`);
    }
    expect(markup).toMatch(/<option value="claude-code" selected="">/);
    expect(markup).not.toContain('value="dsh"');
    expect(markup).not.toContain('role="tablist"');
    expect(markup).not.toContain('aria-label="Task and agent settings"');
    expect(markup).not.toContain('composer-icon');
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
    const codex = generalSettingsViewSchema.parse({ ...view, selected: 'codex', effectiveCommand: 'codex-acp' });
    expect(render(codex)).toMatch(/aria-label="Model"[^>]*disabled/);
    expect(render(codex)).toContain('>default</option>');

    const opencode = generalSettingsViewSchema.parse({
      ...view,
      selected: 'opencode',
      effectiveCommand: 'opencode acp',
    });
    const markup = render(opencode);
    expect(markup).not.toMatch(/aria-label="Model"[^>]*disabled/);
    expect(markup).toContain('value="ollama/qwen3.6"');
    expect(markup).toContain('value="opencode/big-pickle"');
    expect(markup).not.toContain('value="opus"');
  });

  it('selects the model chosen for the provider, and default when none is chosen', () => {
    const view = mockGeneralView();
    const sonnet = generalSettingsViewSchema.parse({
      ...view,
      providers: view.providers.map((provider) =>
        provider.id === 'claude'
          ? { ...provider, model: 'sonnet' }
          : provider,
      ),
    });
    expect(render(sonnet)).toMatch(/<option value="sonnet" selected="">sonnet<\/option>/);
    expect(render(sonnet)).not.toMatch(/<option value="" selected="">/);
  });

  it('sends the chosen model, and default clears it, through the model select', () => {
    const view = mockGeneralView();
    const onModel = vi.fn();
    const state: AgentControlsState = {
      settings: view, files: 0, busy: false, canSend: true,
      contextOpen: false,
    };
    const tree = AgentControls({
      state,
      actions: { onAgent: () => undefined, onModel,
        onToggleContext: () => undefined, onRun: () => undefined },
    });
    const select = findSelect(tree, 'Model');
    expect(select).not.toBeNull();
    select?.props.onChange?.({ target: { value: 'sonnet' } });
    select?.props.onChange?.({ target: { value: '' } });
    expect(onModel.mock.calls).toEqual([['sonnet'], ['']]);
  });

  it('sends the agent picked in the select', () => {
    const onAgent = vi.fn();
    const state: AgentControlsState = {
      settings: mockGeneralView(), files: 0, busy: false, canSend: true, contextOpen: false,
    };
    const tree = AgentControls({
      state,
      actions: { onAgent, onModel: () => undefined,
        onToggleContext: () => undefined, onRun: () => undefined },
    });
    findSelect(tree, 'Agent')?.props.onChange?.({ target: { value: 'codex' } });
    expect(onAgent.mock.calls).toEqual([['codex']]);
  });

  it('does not offer an agent while settings are loading', () => {
    const markup = render(null);
    expect(markup).toMatch(/aria-label="Agent"[^>]*disabled/);
    expect(markup).toContain('>loading…</option>');
  });

  it('shows the chips inline with no status chip, and disables the ones the intake cannot use', () => {
    const markup = renderToStaticMarkup(
      <AgentControls
        state={{ settings: mockGeneralView(), files: 12, busy: false, canSend: true,
          contextOpen: false,
          contextDisabled: true, sendTitle: 'Send with ⌘ or Ctrl Enter' }}
        actions={{ onAgent: () => undefined, onModel: () => undefined,
          onToggleContext: () => undefined, onRun: () => undefined }}
      />,
    );
    expect(markup).not.toContain('composer-chip-status');
    expect(markup).not.toContain('<details');
    expect(markup).not.toContain('aria-label="Agent mode"');
    expect(markup).toMatch(/aria-label="Workspace context"[^>]*disabled/);
    expect(markup).toContain('title="Send with ⌘ or Ctrl Enter"');
  });
  it('replaces Send with a Stop button while a run is busy, and only where stopping is offered', () => {
    const busy = (onStop?: () => void) => renderToStaticMarkup(
      <AgentControls
        state={{ settings: mockGeneralView(), files: 0, busy: true, canSend: true,
          contextOpen: false }}
        actions={{ onAgent: () => undefined, onModel: () => undefined,
          onToggleContext: () => undefined, onRun: () => undefined, onStop }} />,
    );
    const stopping = busy(() => undefined);
    expect(stopping).toContain('aria-label="Stop the running agent"');
    expect(stopping).not.toContain('aria-label="Send message"');
    const withoutStop = busy();
    expect(withoutStop).toContain('aria-label="Send message"');
    expect(withoutStop).not.toContain('Stop the running agent');
  });
});
