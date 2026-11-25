import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { mockGeneralView, mockProjectView, mockUnconfiguredProjectView } from '../lib/settingsMock';
import { GeneralSettingsPanel } from './GeneralSettingsPanel';
import { ProjectSettingsPanel } from './ProjectSettingsPanel';
import { SettingsWorkspace } from './SettingsWorkspace';
import type { GeneralSettingsController } from './useGeneralSettings';

function controller(): GeneralSettingsController {
  return {
    view: mockGeneralView(),
    drafts: {},
    selected: 'claude',
    saving: false,
    saved: false,
    error: null,
    select: () => undefined,
    setCommand: () => undefined,
    save: async () => undefined,
  };
}

describe('settings workspace', () => {
  it('renders the three accessible tabs and honours the initial tab', () => {
    const markup = renderToStaticMarkup(<SettingsWorkspace initialTab="project" />);
    expect(markup).toContain('role="tablist"');
    expect(markup).toContain('id="settings-tab-general"');
    expect(markup).toContain('id="settings-tab-agents"');
    expect(markup).toMatch(/id="settings-tab-project"[^>]*aria-selected="true"/);
    expect(markup).toMatch(/id="settings-tab-general"[^>]*aria-selected="false"/);
    expect(markup).toContain('id="settings-panel-project"');
    expect(markup).toContain('Reading local project settings…');
  });

  it('renders all four providers with detected badges and command overrides', () => {
    const markup = renderToStaticMarkup(<GeneralSettingsPanel controller={controller()} />);
    for (const id of ['opencode', 'codex', 'claude', 'copilot']) {
      expect(markup).toContain(`data-provider="${id}"`);
    }
    expect(markup).toContain('Detected');
    expect(markup).toContain('Not found');
    expect(markup).toContain('aria-label="Command override for Claude"');
    expect(markup).toContain('value="claude -p"');
    expect(markup).toContain('Save general settings');
  });

  it('shows the configured project, its demo source and the reconfigure link', () => {
    const markup = renderToStaticMarkup(<ProjectSettingsPanel view={mockProjectView()} />);
    expect(markup).toContain('fluid-coding');
    expect(markup).toContain('>demo<');
    expect(markup).toContain('apps/web');
    expect(markup).toContain('default trust');
    expect(markup).toContain('href="/setup"');
    expect(markup).toContain('Reconfigure this project');
  });

  it('shows an honest empty state when no project is configured', () => {
    const markup = renderToStaticMarkup(
      <ProjectSettingsPanel view={mockUnconfiguredProjectView()} />,
    );
    expect(markup).toContain('No project configured');
    expect(markup).toContain('/work/not-connected');
    expect(markup).not.toContain('apps/web');
    expect(markup).toContain('Reconfigure this project');
  });
});
