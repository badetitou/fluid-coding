import { describe, expect, it } from 'vitest';
import { generalSettingsViewSchema } from '@fluid-coding/contracts';
import { mockGeneralView } from '../lib/settingsMock';
import {
  DEFAULT_MODEL,
  applyPatchToView,
  buildGeneralPatch,
  commandWithModel,
  modelPatch,
  nextSettingsTab,
  providerModel,
  selectedModel,
} from './model';

describe('settings workspace model', () => {
  it('switches tabs with arrows, Home and End', () => {
    expect(nextSettingsTab('general', 'ArrowRight')).toBe('project');
    expect(nextSettingsTab('project', 'ArrowRight')).toBe('agents');
    expect(nextSettingsTab('general', 'ArrowLeft')).toBe('agents');
    expect(nextSettingsTab('project', 'End')).toBe('agents');
    expect(nextSettingsTab('project', 'Home')).toBe('general');
    expect(nextSettingsTab('general', 'Enter')).toBeNull();
  });

  it('builds a minimal patch with only explicit changes', () => {
    const view = mockGeneralView();
    expect(buildGeneralPatch(view, view.selected, {})).toEqual({});
    expect(buildGeneralPatch(view, 'codex', { claude: 'claude -p --output-format json' })).toEqual({
      selected: 'codex',
    });
    expect(buildGeneralPatch(view, view.selected, { codex: 'codex --full-access' })).toEqual({
      commands: { codex: 'codex --full-access' },
    });
    expect(buildGeneralPatch(view, view.selected, { codex: '  ' })).toEqual({});
    expect(buildGeneralPatch(view, view.selected, {}, view.theme, 'right')).toEqual({
      railPosition: 'right',
    });
  });

  it('builds and applies the machine-level Changes view mode patch', () => {
    const view = mockGeneralView();
    expect(
      buildGeneralPatch(view, view.selected, {}, view.theme, view.railPosition, undefined, undefined, 'tree'),
    ).toEqual({ changesViewMode: 'tree' });
    expect(
      buildGeneralPatch(view, view.selected, {}, view.theme, view.railPosition, undefined, undefined, 'list'),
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
      buildGeneralPatch(view, view.selected, {}, view.theme, view.railPosition, {
        sessionTracing: view.sessionTracing,
        captureGenAiContent: view.captureGenAiContent,
      }),
    ).toEqual({});
    expect(
      buildGeneralPatch(view, view.selected, {}, view.theme, view.railPosition, {
        sessionTracing: false,
        captureGenAiContent: true,
      }),
    ).toEqual({ sessionTracing: false, captureGenAiContent: true });
    const next = generalSettingsViewSchema.parse(
      applyPatchToView(view, { sessionTracing: false, captureGenAiContent: true }),
    );
    expect(next.sessionTracing).toBe(false);
    expect(next.captureGenAiContent).toBe(true);
    expect(view.sessionTracing).toBe(true);
    expect(view.captureGenAiContent).toBe(false);
  });

  it('proposes the first installed model and rebuilds the command from the provider template', () => {
    const view = mockGeneralView();
    const ollama = view.providers.find((provider) => provider.id === 'ollama');
    expect(ollama).toBeDefined();
    if (!ollama) return;
    expect(providerModel(ollama, ollama.command)).toBe('llama3:latest');
    expect(commandWithModel(ollama, 'qwen2.5-coder:7b')).toBe('ollama run qwen2.5-coder:7b');

    const saved = applyPatchToView(view, {
      commands: { ollama: 'ollama run qwen2.5-coder:7b' },
    });
    const chosen = saved.providers.find((provider) => provider.id === 'ollama');
    expect(chosen && providerModel(chosen, chosen.command)).toBe('qwen2.5-coder:7b');
    expect(modelPatch(ollama, 'qwen2.5-coder:7b')).toEqual({
      commands: { ollama: 'ollama run qwen2.5-coder:7b' },
    });
    expect(modelPatch(ollama, 'not-installed')).toEqual({});
  });

  it('applies a saved patch to a view without touching state or storage', () => {
    const view = mockGeneralView();
    const patch = buildGeneralPatch(view, 'opencode', { opencode: 'opencode --print' });
    const next = generalSettingsViewSchema.parse(applyPatchToView(view, patch));
    expect(next.selected).toBe('opencode');
    expect(next.effectiveCommand).toBe('opencode --print');
    expect(next.providers.find((provider) => provider.id === 'opencode')?.source).toBe('override');
    expect(next.providers.find((provider) => provider.id === 'claude')?.source).toBe('default');
    expect(view.selected).toBe('claude');
  });
});

describe('chat model selection', () => {
  const claudeOf = (view: ReturnType<typeof mockGeneralView>) =>
    view.providers.find((provider) => provider.id === 'claude');

  it('keeps default when the saved command names no model', () => {
    const view = mockGeneralView();
    const claude = claudeOf(view);
    expect(claude).toBeDefined();
    if (!claude) return;
    expect(claude.models).toEqual(['opus', 'sonnet', 'haiku']);
    expect(providerModel(claude, claude.command)).toBeNull();
    expect(selectedModel(view)).toBeUndefined();
  });

  it('writes the chosen model as the command and sends it with the chat request', () => {
    const view = mockGeneralView();
    const claude = claudeOf(view);
    if (!claude) throw new Error('claude provider missing');
    expect(modelPatch(claude, 'sonnet')).toEqual({
      commands: { claude: 'claude -p --output-format json --model sonnet' },
    });
    const chosen = generalSettingsViewSchema.parse(
      applyPatchToView(view, modelPatch(claude, 'sonnet')),
    );
    expect(selectedModel(chosen)).toBe('sonnet');
    expect(modelPatch(claude, 'not-a-model')).toEqual({});
  });

  it('clears the override when default is chosen, back to the provider default', () => {
    const view = mockGeneralView();
    const claude = claudeOf(view);
    if (!claude) throw new Error('claude provider missing');
    expect(DEFAULT_MODEL).toBe('');
    expect(modelPatch(claude, DEFAULT_MODEL)).toEqual({ clearCommands: ['claude'] });

    const chosen = applyPatchToView(view, modelPatch(claude, 'opus'));
    const reset = generalSettingsViewSchema.parse(
      applyPatchToView(chosen, modelPatch(claude, DEFAULT_MODEL), {
        claude: 'claude -p --output-format json',
      }),
    );
    const after = claudeOf(reset);
    expect(after?.command).toBe('claude -p --output-format json');
    expect(after?.source).toBe('default');
    expect(selectedModel(reset)).toBeUndefined();
  });

  it('writes no clear for a provider without a model template', () => {
    const view = mockGeneralView();
    const codex = view.providers.find((provider) => provider.id === 'codex');
    if (!codex) throw new Error('codex provider missing');
    expect(modelPatch(codex, DEFAULT_MODEL)).toEqual({});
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
});
