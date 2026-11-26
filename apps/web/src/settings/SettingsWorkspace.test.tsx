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

  it('shows demo fixtures instead of claiming a server connection in mock mode', () => {
    const markup = renderToStaticMarkup(<SettingsWorkspace />);
    expect(markup).toContain('demo fixtures');
    expect(markup).not.toContain('server connected');
    expect(markup).not.toContain('demo data');
  });

  it('renders all five providers with detected badges and command overrides', () => {
    const markup = renderToStaticMarkup(<GeneralSettingsPanel controller={controller()} />);
    for (const id of ['opencode', 'codex', 'claude', 'copilot', 'ollama']) {
      expect(markup).toContain(`data-provider="${id}"`);
    }
    expect(markup).toContain('Detected');
    expect(markup).toContain('Not found');
    expect(markup).toContain('aria-label="Command override for Claude"');
    expect(markup).toContain('value="claude -p --output-format json"');
    expect(markup).toContain('aria-label="Model for Ollama"');
    expect(markup).toContain('value="llama3:latest"');
    expect(markup).toContain('value="qwen2.5-coder:7b"');
    expect(markup).toContain('applied as you change it');
    expect(markup).not.toContain('Save general settings');
    expect(markup).toContain('Record local agent traces');
    expect(markup).toContain('Capture prompts and tool content');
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

  it('surfaces a project read error in an alert instead of staying silent', () => {
    const markup = renderToStaticMarkup(
      <ProjectSettingsPanel view={null} error="/settings/project failed: 500" />,
    );
    expect(markup).toMatch(
      /role="alert"[^>]*>Could not read project settings: \/settings\/project failed: 500/,
    );
    expect(markup).toContain('Project settings are unavailable.');
    expect(markup).not.toContain('Reading local project settings…');
  });

  it('keeps the project view visible when a read error is reported', () => {
    const markup = renderToStaticMarkup(
      <ProjectSettingsPanel view={mockProjectView()} error="stale health snapshot" />,
    );
    expect(markup).toContain('role="alert"');
    expect(markup).toContain('fluid-coding');
    expect(markup).toContain('stale health snapshot');
  });
});
