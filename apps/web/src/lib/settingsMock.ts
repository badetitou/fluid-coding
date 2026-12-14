import {
  generalSettingsViewSchema,
  projectSettingsViewSchema,
  type GeneralSettingsPatch,
  type GeneralSettingsView,
  type ProjectSettingsView,
} from '@fluid-coding/contracts';
import { repo } from '../mock/repo';
import { applyPatchToView } from '../settings/model';

/** Mock-first fixtures: the same shapes the Rust server returns, parsed by the shared contracts. */

const initialGeneral = generalSettingsViewSchema.parse({
  version: 1,
  providers: [
    {
      id: 'opencode',
      label: 'opencode',
      command: 'opencode acp',
      detected: false,
      path: null,
      source: 'default',
      models: ['ollama/qwen3.6', 'opencode/big-pickle'],
      modelsInstalled: true,
      takesModel: true,
    },
    {
      id: 'codex',
      label: 'Codex',
      command: 'codex-acp',
      detected: false,
      path: null,
      source: 'default',
      installHint: 'npm i -g @agentclientprotocol/codex-acp',
    },
    {
      id: 'claude',
      label: 'Claude',
      command: 'claude-agent-acp',
      detected: true,
      path: '/usr/local/bin/claude-agent-acp',
      source: 'default',
      models: ['opus', 'sonnet', 'haiku'],
      modelsInstalled: false,
      takesModel: true,
      installHint: 'npm i -g @agentclientprotocol/claude-agent-acp',
    },
    {
      id: 'copilot',
      label: 'Copilot',
      command: 'copilot --acp',
      detected: false,
      path: null,
      source: 'default',
    },
    {
      id: 'dsh',
      label: 'DeepSeek Harness',
      command: 'dsh --profile acp',
      detected: false,
      path: null,
      source: 'default',
    },
  ],
  agents: [
    { id: 'opencode', label: 'opencode CLI', provider: 'opencode' },
    { id: 'claude-code', label: 'Claude Code CLI', provider: 'claude' },
    { id: 'codex', label: 'Codex CLI', provider: 'codex' },
  ],
  defaultAgent: 'claude-code',
  selected: 'claude',
  effectiveCommand: 'claude-agent-acp',
  railPosition: 'left',
  changesViewMode: 'list',
  cleanupClosedIssueBranches: true,
  // Only the built-ins serve the demo, so the forge plugin picker stays hidden.
  forgePlugins: [
    {
      provider: 'github',
      selected: 'forge:github',
      plugins: [{ id: 'forge:github', label: 'GitHub' }],
    },
    {
      provider: 'gitlab',
      selected: 'forge:gitlab',
      plugins: [{ id: 'forge:gitlab', label: 'GitLab' }],
    },
  ],
});

const initialProject = projectSettingsViewSchema.parse({
  configured: true,
  id: 'fluid-coding',
  name: repo.name,
  root: repo.root,
  repos: [
    { key: 'web', path: 'apps/web', languages: ['typescript'] },
    { key: 'server', path: 'crates/fluid-server', languages: ['rust'] },
  ],
  defaultTrust: 'task',
  plugins: ['ts-static', 'rust-static'],
  tags: ['core', 'frontend'],
  taskProviders: ['local', 'github'],
  dataSource: 'demo',
  warnings: ['Indexed from mock fixtures; no local project was read.'],
});

let currentGeneral: GeneralSettingsView = generalSettingsViewSchema.parse(initialGeneral);

export function mockGeneralView(): GeneralSettingsView {
  return generalSettingsViewSchema.parse(currentGeneral);
}

/** The command each provider returns to when its override is cleared, as the server proposes it. */
const defaultCommands = Object.fromEntries(
  initialGeneral.providers.map((provider) => [provider.id, provider.command]),
);

export function mockPatchGeneral(patch: GeneralSettingsPatch): GeneralSettingsView {
  currentGeneral = generalSettingsViewSchema.parse(
    applyPatchToView(currentGeneral, patch, defaultCommands),
  );
  return mockGeneralView();
}

export function mockProjectView(): ProjectSettingsView {
  return projectSettingsViewSchema.parse(initialProject);
}

export function mockUnconfiguredProjectView(): ProjectSettingsView {
  return projectSettingsViewSchema.parse({
    configured: false,
    id: null,
    name: '',
    root: '/work/not-connected',
    repos: [],
    defaultTrust: 'task',
    plugins: [],
    tags: [],
    taskProviders: [],
    dataSource: 'demo',
    warnings: [],
  });
}
