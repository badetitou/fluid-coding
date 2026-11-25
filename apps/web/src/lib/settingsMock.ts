import {
  generalSettingsViewSchema,
  projectSettingsViewSchema,
  type GeneralSettingsPatch,
  type GeneralSettingsView,
  type ProjectSettingsView,
} from '@fluid-coding/contracts';
import { repo } from '../mock/data';
import { applyPatchToView } from '../settings/model';

/** Mock-first fixtures: the same shapes the Rust server returns, parsed by the shared contracts. */

const initialGeneral = generalSettingsViewSchema.parse({
  version: 1,
  providers: [
    {
      id: 'opencode',
      label: 'opencode',
      command: 'opencode',
      detected: false,
      path: null,
      source: 'default',
    },
    {
      id: 'codex',
      label: 'Codex',
      command: 'codex',
      detected: false,
      path: null,
      source: 'default',
    },
    {
      id: 'claude',
      label: 'Claude',
      command: 'claude -p',
      detected: true,
      path: '/usr/local/bin/claude',
      source: 'default',
    },
    {
      id: 'copilot',
      label: 'Copilot',
      command: 'copilot',
      detected: false,
      path: null,
      source: 'default',
    },
  ],
  selected: 'claude',
  effectiveCommand: 'claude -p',
  railPosition: 'left',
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
  taskProviders: ['local', 'github'],
  dataSource: 'demo',
  warnings: ['Indexed from mock fixtures; no local project was read.'],
});

let currentGeneral: GeneralSettingsView = generalSettingsViewSchema.parse(initialGeneral);

export function mockGeneralView(): GeneralSettingsView {
  return generalSettingsViewSchema.parse(currentGeneral);
}

export function mockPatchGeneral(patch: GeneralSettingsPatch): GeneralSettingsView {
  currentGeneral = generalSettingsViewSchema.parse(applyPatchToView(currentGeneral, patch));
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
    taskProviders: [],
    dataSource: 'demo',
    warnings: [],
  });
}
