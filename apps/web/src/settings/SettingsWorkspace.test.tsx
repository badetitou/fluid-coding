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
    defaultAgent: 'claude-code',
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
    expect(markup.match(/role="tab"/g)).toHaveLength(3);
    expect(markup).toMatch(/role="tab"[^>]*aria-selected="true"[^>]*>Project</);
    expect(markup).toMatch(/role="tab"[^>]*aria-selected="false"[^>]*>General</);
    expect(markup).toMatch(/role="tab"[^>]*aria-selected="false"[^>]*>Agents</);
    expect(markup).toContain('role="tabpanel"');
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
    for (const id of ['opencode', 'codex', 'claude', 'copilot', 'dsh']) {
      expect(markup).toContain(`data-provider="${id}"`);
    }
    expect(markup).toContain('Detected');
    expect(markup).toContain('Not found');
    expect(markup).toContain('aria-label="Command override for Claude"');
    expect(markup).toContain('value="claude-agent-acp"');
    expect(markup).toContain('value="opencode acp"');
    expect(markup).toContain('value="dsh --profile acp"');
    // The model is picked in the chat, never in the settings, and Ollama is gone.
    expect(markup).not.toContain('aria-label="Model for');
    expect(markup).not.toContain('Ollama');
    expect(markup).not.toContain('Installed model');
    // An adapter that is not installed is explained, with its install command.
    expect(markup).toContain('npm i -g @agentclientprotocol/codex-acp');
    expect(markup).not.toContain('npm i -g @agentclientprotocol/claude-agent-acp');
    expect(markup).toContain('applied as you change it');
    expect(markup).not.toContain('Save general settings');
    expect(markup).toContain('Record local agent traces');
    expect(markup).toContain('Capture prompts and tool content');
    expect(markup.match(/role="switch"/g)).toHaveLength(3);
    expect(markup).toContain('aria-label="Interface theme"');
    expect(markup).toContain('aria-label="Navigation bar position"');
  });

  it('shows the configured project, its demo source and the reconfigure link', () => {
    const markup = renderToStaticMarkup(
      <ProjectSettingsPanel controller={projectController(mockProjectView())} />,
    );
    expect(markup).toContain('fluid-coding');
    expect(markup).toContain('>demo<');
    expect(markup).toContain('apps/web');
    expect(markup).toContain('aria-label="default mode"');
    // The select shows the saved mode; its options are rendered when it opens.
    expect(markup).toMatch(/role="combobox"[^>]*aria-label="default mode"/);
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

  it('surfaces a project read error in an alert instead of staying silent', () => {
    const markup = renderToStaticMarkup(
      <ProjectSettingsPanel
        controller={{
          ...projectController(mockProjectView()),
          view: null,
          draft: null,
          error: '/settings/project failed: 500',
        }}
      />,
    );
    expect(markup).toMatch(
      /role="alert"[^>]*>Could not load or save project settings: \/settings\/project failed: 500/,
    );
    expect(markup).toContain('Project settings are unavailable.');
    expect(markup).not.toContain('Reading local project settings…');
  });

  it('keeps the project view visible when a read error is reported', () => {
    const markup = renderToStaticMarkup(
      <ProjectSettingsPanel
        controller={{ ...projectController(mockProjectView()), error: 'stale health snapshot' }}
      />,
    );
    expect(markup).toContain('role="alert"');
    expect(markup).toContain('fluid-coding');
    expect(markup).toContain('stale health snapshot');
  });
});
