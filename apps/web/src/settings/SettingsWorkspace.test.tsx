import type { ProjectSettingsView } from '@fluid-coding/contracts';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { mockGeneralView, mockProjectView, mockUnconfiguredProjectView } from '../lib/settingsMock';
import { GeneralSettingsPanel } from './GeneralSettingsPanel';
import { draftFromView } from './projectModel';
import { ProjectSettingsPanel } from './ProjectSettingsPanel';
import { SettingsWorkspace } from './SettingsWorkspace';
import type { GeneralSettingsController } from './useGeneralSettings';
import type { ProjectSettingsController } from './useProjectSettings';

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

function projectController(view: ProjectSettingsView): ProjectSettingsController {
  return {
    view,
    draft: draftFromView(view),
    dirty: false,
    saving: false,
    saved: false,
    error: null,
    setDefaultTrust: () => undefined,
    setPlugins: () => undefined,
    setTaskProviders: () => undefined,
    save: () => undefined,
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
    const markup = renderToStaticMarkup(
      <ProjectSettingsPanel controller={projectController(mockProjectView())} />,
    );
    expect(markup).toContain('fluid-coding');
    expect(markup).toContain('>demo<');
    expect(markup).toContain('apps/web');
    expect(markup).toContain('aria-label="default trust"');
    expect(markup).toContain('aria-label="plugins"');
    expect(markup).toContain('value="ts-static, rust-static"');
    expect(markup).toContain('Save project settings');
    expect(markup).toContain('href="/setup"');
    expect(markup).toContain('Reconfigure this project');
  });

  it('shows save progress and inline errors from the controller', () => {
    const view = mockProjectView();
    const saving = renderToStaticMarkup(
      <ProjectSettingsPanel controller={{ ...projectController(view), dirty: true, saving: true }} />,
    );
    expect(saving).toContain('Saving…');
    const failed = renderToStaticMarkup(
      <ProjectSettingsPanel
        controller={{ ...projectController(view), error: 'PATCH /projects failed: read-only' }}
      />,
    );
    expect(failed).toContain('role="alert"');
    expect(failed).toContain('PATCH /projects failed: read-only');
  });

  it('shows an honest empty state when no project is configured', () => {
    const markup = renderToStaticMarkup(
      <ProjectSettingsPanel controller={projectController(mockUnconfiguredProjectView())} />,
    );
    expect(markup).toContain('No project configured');
    expect(markup).toContain('/work/not-connected');
    expect(markup).not.toContain('apps/web');
    expect(markup).toContain('Reconfigure this project');
  });
});
