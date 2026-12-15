import { describe, expect, it } from 'vitest';
import { generalSettingsViewSchema } from '@fluid-coding/contracts';
import { mockGeneralView } from '../lib/settingsMock';
import {
  DEFAULT_MODEL,
  applyPatchToView,
  buildGeneralPatch,
  modelPatch,
  providerModel,
  railTab,
  selectedModel,
  settingsRail,
  toggleLevel,
} from './model';

describe('settings workspace model', () => {
  it('builds a minimal patch with only explicit changes', () => {
    const view = mockGeneralView();
    expect(buildGeneralPatch(view, view.defaultAgent, {})).toEqual({});
    expect(buildGeneralPatch(view, 'codex', { claude: 'claude-agent-acp' })).toEqual({
      defaultAgent: 'codex',
    });
    expect(buildGeneralPatch(view, 'extra-agent', {})).toEqual({ defaultAgent: 'extra-agent' });
    expect(buildGeneralPatch(view, view.defaultAgent, { codex: 'codex --full-access' })).toEqual({
      commands: { codex: 'codex --full-access' },
    });
    expect(buildGeneralPatch(view, view.defaultAgent, { codex: '  ' })).toEqual({});
    expect(buildGeneralPatch(view, view.defaultAgent, {}, view.theme, 'right')).toEqual({
      railPosition: 'right',
    });
  });

  it('builds and applies the machine-level Changes view mode patch', () => {
    const view = mockGeneralView();
    expect(
      buildGeneralPatch(view, view.defaultAgent, {}, view.theme, view.railPosition, undefined, undefined, 'tree'),
    ).toEqual({ changesViewMode: 'tree' });
    expect(
      buildGeneralPatch(view, view.defaultAgent, {}, view.theme, view.railPosition, undefined, undefined, 'list'),
    ).toEqual({});
    const next = generalSettingsViewSchema.parse(
      applyPatchToView(view, { changesViewMode: 'tree' }),
    );
    expect(next.changesViewMode).toBe('tree');
    expect(view.changesViewMode).toBe('list');
  });

  it('builds and applies the local trace settings patch', () => {
    const view = mockGeneralView();
    expect(
      buildGeneralPatch(view, view.defaultAgent, {}, view.theme, view.railPosition, {
        sessionTracing: view.sessionTracing,
        captureContent: [...view.captureContent],
      }),
    ).toEqual({});
    expect(
      buildGeneralPatch(view, view.defaultAgent, {}, view.theme, view.railPosition, {
        sessionTracing: false,
        captureContent: ['results', 'messages'],
      }),
    ).toEqual({ sessionTracing: false, captureContent: ['results', 'messages'] });
    const next = generalSettingsViewSchema.parse(
      applyPatchToView(view, { sessionTracing: false, captureContent: ['messages'] }),
    );
    expect(next.sessionTracing).toBe(false);
    expect(next.captureContent).toEqual(['messages']);
    expect(view.sessionTracing).toBe(true);
    expect(view.captureContent).toEqual([]);
    expect(toggleLevel([], 'results', true)).toEqual(['results']);
    expect(toggleLevel(['results', 'messages'], 'messages', false)).toEqual(['results']);
    expect(toggleLevel(['results'], 'messages', true)).toEqual(['messages', 'results']);
  });

  it('lists each provider with its ACP command and no Ollama', () => {
    const view = mockGeneralView();
    expect(view.providers.map((provider) => [provider.id, provider.command])).toEqual([
      ['opencode', 'opencode acp'],
      ['codex', 'codex-acp'],
      ['claude', 'claude-agent-acp'],
      ['copilot', 'copilot --acp'],
      ['dsh', 'dsh --profile acp'],
    ]);
    expect(view.providers.find((provider) => provider.id === 'codex')?.installHint).toContain(
      '@agentclientprotocol/codex-acp',
    );
  });

  it('applies a saved patch to a view without touching state or storage', () => {
    const view = mockGeneralView();
    const patch = buildGeneralPatch(view, 'opencode', { opencode: 'opencode --print' });
    const next = generalSettingsViewSchema.parse(applyPatchToView(view, patch));
    expect(next.defaultAgent).toBe('opencode');
    expect(next.selected).toBe('opencode');
    const installed = applyPatchToView(view, { defaultAgent: 'extra-agent' });
    expect(installed.defaultAgent).toBe('extra-agent');
    expect(installed.selected).toBeNull();
    expect(next.effectiveCommand).toBe('opencode --print');
    expect(next.providers.find((provider) => provider.id === 'opencode')?.source).toBe('override');
    expect(next.providers.find((provider) => provider.id === 'claude')?.source).toBe('default');
    expect(view.selected).toBe('claude');
    expect(view.defaultAgent).toBe('claude-code');
  });
});

describe('chat model selection', () => {
  const claudeOf = (view: ReturnType<typeof mockGeneralView>) =>
    view.providers.find((provider) => provider.id === 'claude');

  it('keeps default when no model was chosen', () => {
    const view = mockGeneralView();
    const claude = claudeOf(view);
    expect(claude).toBeDefined();
    if (!claude) return;
    expect(claude.models).toEqual(['opus', 'sonnet', 'haiku']);
    expect(providerModel(claude)).toBeNull();
    expect(selectedModel(view)).toBeUndefined();
  });

  it('stores the chosen model beside the command and sends it with the chat request', () => {
    const view = mockGeneralView();
    const claude = claudeOf(view);
    if (!claude) throw new Error('claude provider missing');
    expect(modelPatch(claude, 'sonnet')).toEqual({ modelChoices: { claude: 'sonnet' } });
    const chosen = generalSettingsViewSchema.parse(
      applyPatchToView(view, modelPatch(claude, 'sonnet')),
    );
    expect(selectedModel(chosen)).toBe('sonnet');
    expect(modelPatch(claude, 'not-a-model')).toEqual({});
  });

  it('clears the choice when default is chosen', () => {
    const view = mockGeneralView();
    const claude = claudeOf(view);
    if (!claude) throw new Error('claude provider missing');
    expect(DEFAULT_MODEL).toBe('');
    expect(modelPatch(claude, DEFAULT_MODEL)).toEqual({ modelChoices: { claude: null } });

    const chosen = applyPatchToView(view, modelPatch(claude, 'opus'));
    expect(selectedModel(chosen)).toBe('opus');
    const reset = generalSettingsViewSchema.parse(
      applyPatchToView(chosen, modelPatch(claude, DEFAULT_MODEL)),
    );
    const after = claudeOf(reset);
    expect(after?.command).toBe('claude-agent-acp');
    expect(after?.source).toBe('default');
    expect(selectedModel(reset)).toBeUndefined();
  });

  it('writes no clear for a provider that takes no model', () => {
    const view = mockGeneralView();
    const codex = view.providers.find((provider) => provider.id === 'codex');
    if (!codex) throw new Error('codex provider missing');
    expect(modelPatch(codex, DEFAULT_MODEL)).toEqual({});
  });
});

describe('issue-close branch cleanup patch', () => {
  it('writes the cleanup setting only when it differs from the saved view', () => {
    const view = generalSettingsViewSchema.parse({
      version: 1,
      providers: [],
      selected: null,
      effectiveCommand: 'claude -p',
    });
    expect(view.cleanupClosedIssueBranches).toBe(true);
    const off = { ...view, cleanupClosedIssueBranches: false };
    expect(
      buildGeneralPatch(view, null, {}, undefined, undefined, undefined, undefined, undefined, false),
    ).toEqual({ cleanupClosedIssueBranches: false });
    expect(
      buildGeneralPatch(view, null, {}, undefined, undefined, undefined, undefined, undefined, true),
    ).toEqual({});
    expect(
      applyPatchToView(view, { cleanupClosedIssueBranches: false }).cleanupClosedIssueBranches,
    ).toBe(false);
    expect(applyPatchToView(off, {}).cleanupClosedIssueBranches).toBe(false);
  });
});

describe('branch delete confirmation patch', () => {
  it('writes the setting only when it differs from the saved view', () => {
    const view = generalSettingsViewSchema.parse({
      version: 1,
      providers: [],
      selected: null,
      effectiveCommand: 'claude -p',
    });
    expect(buildGeneralPatch(view, null, {}, undefined, undefined, undefined, true)).toEqual({});
    expect(buildGeneralPatch(view, null, {}, undefined, undefined, undefined, false)).toEqual({
      confirmBranchDelete: false,
    });
    expect(applyPatchToView(view, { confirmBranchDelete: false }).confirmBranchDelete).toBe(false);
  });

  it('folds the agents tab into General on the two-entry rail', () => {
    expect(settingsRail).toEqual(['general', 'project']);
    expect(railTab('agents')).toBe('general');
    expect(railTab('project')).toBe('project');
  });
});
