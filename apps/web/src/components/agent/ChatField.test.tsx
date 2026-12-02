import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { mockGeneralView } from '../../lib/settingsMock';
import { ChatField, type ChatFieldActions, type ChatFieldControls, type ChatFieldView } from './ChatField';

const view: ChatFieldView = {
  value: 'next task', label: 'Describe a task for this project', placeholder: 'Describe a task…',
  canSend: true,
};
const actions: ChatFieldActions = {
  onChange: () => undefined, onSubmit: () => undefined, onKeyDown: () => undefined,
  onProvider: () => undefined, onModel: () => undefined,
};
const controls: ChatFieldControls = {
  settings: mockGeneralView(),
  files: ['apps/web/src/App.tsx', 'apps/web/src/pages/NowPage.tsx', 'crates/fluid-server/src/main.rs'],
};

function render(overrides: Partial<ChatFieldView> = {}) {
  return renderToStaticMarkup(
    <ChatField view={{ ...view, ...overrides }} actions={actions} controls={controls} />,
  );
}

describe('ChatField', () => {
  it('renders the shared field: prompt line, selects, context and send, with no settings popover', () => {
    const markup = render();
    expect(markup).toContain('class="composer-input"');
    expect(markup).toContain('composer-prompt-mark');
    expect(markup).toContain('aria-label="Describe a task for this project"');
    for (const label of ['LLM provider', 'Model', 'Workspace context']) {
      expect(markup).toContain(`aria-label="${label}"`);
    }
    expect(markup).not.toContain('aria-label="Task and agent settings"');
    expect(markup).not.toContain('composer-agent');
    expect(markup).not.toContain('Active command');
    expect(markup).not.toContain('More settings');
    expect(markup).not.toContain('Issue');
    expect(markup).not.toContain('aria-label="Agent mode"');
    expect(markup).toContain('aria-label="Send message"');
    expect(markup).not.toContain('composer-chip-status');
    expect(markup).not.toContain('composer-details');
    expect(markup).not.toContain('<details');
  });

  it('can keep the intake-only chips visible but disabled', () => {
    const markup = render({ contextDisabled: true });
    expect(markup).toMatch(/aria-label="Workspace context"[^>]*disabled/);
    expect(markup).toContain('aria-label="LLM provider"');
  });
});
