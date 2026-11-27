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
      command: 'opencode run --format json',
      detected: false,
      path: null,
      source: 'default',
    },
    {
      id: 'codex',
      label: 'Codex',
      command: 'codex exec --json',
      detected: false,
      path: null,
      source: 'default',
    },
    {
      id: 'claude',
      label: 'Claude',
      command: 'claude -p --output-format json',
      detected: true,
      path: '/usr/local/bin/claude',
      source: 'default',
      models: ['opus', 'sonnet', 'haiku'],
      modelsInstalled: false,
      modelCommand: 'claude -p --output-format json --model {model}',
    },
    {
      id: 'copilot',
      label: 'Copilot',
      command: 'copilot -p',
      detected: false,
      path: null,
      source: 'default',
    },
    {
      id: 'ollama',
      label: 'Ollama',
      command: 'ollama run llama3:latest',
      detected: false,
      path: null,
      source: 'default',
      models: ['llama3:latest', 'qwen2.5-coder:7b'],
      modelsInstalled: true,
      modelCommand: 'ollama run {model}',
    },
  ],
  selected: 'claude',
  effectiveCommand: 'claude -p --output-format json',
  railPosition: 'left',
  changesViewMode: 'list',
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
  defaultTrust: 'propose',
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
    defaultTrust: 'propose',
    plugins: [],
    tags: [],
    taskProviders: [],
    dataSource: 'demo',
    warnings: [],
  });
}
