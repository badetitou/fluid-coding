import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import {
  forgeProviderViewSchema,
  generalSettingsPatchSchema,
  generalSettingsViewSchema,
  llmProviderIdSchema,
  llmProviderSchema,
  projectSettingsViewSchema,
} from './settings';
import { themeIdSchema, themeTokensSchema } from './theme';

const fixtureDir = resolve(dirname(fileURLToPath(import.meta.url)), '../../../fixtures/contracts');
const load = (name: string): unknown =>
  JSON.parse(readFileSync(resolve(fixtureDir, name), 'utf8')) as unknown;

const provider = {
  id: 'claude',
  label: 'Claude',
  command: 'claude -p',
  detected: true,
  path: '/usr/local/bin/claude',
  source: 'default',
};

const general = {
  version: 1,
  providers: [
    provider,
    { ...provider, id: 'opencode', label: 'opencode', command: 'opencode', detected: false, path: null },
  ],
  selected: 'claude',
  effectiveCommand: 'claude -p',
  theme: 'fluid-dark',
  railPosition: 'left',
};

const project = {
  configured: true,
  id: 'atlas',
  name: 'Atlas',
  root: '/work/atlas',
  repos: [{ key: 'web', path: 'apps/web', languages: ['typescript'] }],
  defaultTrust: 'task',
  plugins: ['ts-static'],
  tags: ['core', 'frontend'],
  taskProviders: ['local'],
  dataSource: 'real',
  warnings: [],
};

describe('settings wire contract', () => {
  it('parses valid general and project views', () => {
    expect(generalSettingsViewSchema.parse(general).selected).toBe('claude');
    expect(generalSettingsViewSchema.parse(general).theme).toBe('fluid-dark');
    expect(generalSettingsViewSchema.parse(general).railPosition).toBe('left');
    expect(generalSettingsViewSchema.parse({ ...general, theme: undefined }).theme).toBe(
      'fluid-dark',
    );
    expect(generalSettingsViewSchema.parse({ ...general, railPosition: undefined }).railPosition).toBe(
      'left',
    );
    expect(generalSettingsViewSchema.parse(general).sessionTracing).toBe(true);
    expect(generalSettingsViewSchema.parse(general).captureContent).toEqual([]);
    expect(generalSettingsViewSchema.parse(general).changesViewMode).toBe('list');
    expect(generalSettingsViewSchema.parse(general).cleanupClosedIssueBranches).toBe(true);
    expect(
      generalSettingsViewSchema.parse({ ...general, changesViewMode: 'tree' }).changesViewMode,
    ).toBe('tree');
    expect(
      generalSettingsViewSchema.parse({ ...general, sessionTracing: false, captureContent: ['results'] }),
    ).toMatchObject({ sessionTracing: false, captureContent: ['results'] });
    expect(llmProviderSchema.parse(provider).detected).toBe(true);
    const parsed = projectSettingsViewSchema.parse(project);
    expect(parsed.repos[0]?.key).toBe('web');
    expect(parsed.dataSource).toBe('real');
    expect(
      projectSettingsViewSchema.parse({ ...project, configured: false, id: null, repos: [] }),
    ).toMatchObject({ configured: false, repos: [] });
  });

  it('parses the shared forge plugin fixture and defaults to no choices', () => {
    const fixture = load('settings-forge-plugins.json') as Record<string, unknown>;
    const view = generalSettingsViewSchema.parse({ ...general, forgePlugins: fixture.view });
    expect(view.forgePlugins.map((entry) => entry.selected)).toEqual(['refforge', 'forge:gitlab']);
    expect(view.forgePlugins[0]?.plugins.map((plugin) => plugin.id)).toEqual([
      'forge:github',
      'refforge',
    ]);
    expect(generalSettingsViewSchema.parse(general).forgePlugins).toEqual([]);
    expect(forgeProviderViewSchema.parse(fixture.unavailable).error).toContain('gone');
    expect(generalSettingsPatchSchema.parse(fixture.patch).forgePlugins).toEqual({
      github: 'refforge',
      gitlab: null,
    });
    expect(
      generalSettingsPatchSchema.safeParse({ forgePlugins: { gitea: 'x' } }).success,
    ).toBe(false);
  });

  it('parses the shared project view fixture with its tags intact', () => {
    const view = projectSettingsViewSchema.parse(load('settings-project.json'));
    expect(view.defaultTrust).toBe('ask');
    expect(view.tags).toEqual(['core', 'frontend']);
    expect(view.taskProviders).toEqual(['local', 'github']);
  });

  it('lists the ACP providers and no longer accepts Ollama', () => {
    expect(llmProviderIdSchema.options).toEqual(['opencode', 'codex', 'claude', 'copilot', 'dsh']);
    expect(llmProviderIdSchema.safeParse('ollama').success).toBe(false);
    const dsh = llmProviderSchema.parse({
      ...provider,
      id: 'dsh',
      label: 'DeepSeek Harness',
      command: 'dsh --profile acp',
    });
    expect(dsh.models).toEqual([]);
    expect(dsh.takesModel).toBe(false);
    expect(dsh.installHint).toBeNull();
    expect(dsh.model).toBeNull();
    expect(
      llmProviderSchema.parse({ ...dsh, takesModel: true, model: 'opus', installHint: 'npm i -g x' }),
    ).toMatchObject({ takesModel: true, model: 'opus', installHint: 'npm i -g x' });
    expect(
      generalSettingsPatchSchema.parse({ defaultAgent: 'codex', selected: 'ollama' }),
    ).toEqual({ defaultAgent: 'codex' });
    expect(
      generalSettingsPatchSchema.parse({ modelChoices: { claude: 'opus', opencode: null } })
        .modelChoices,
    ).toEqual({ claude: 'opus', opencode: null });
    expect(
      generalSettingsPatchSchema.parse({ clearCommands: ['claude'] }).clearCommands,
    ).toEqual(['claude']);
    expect(generalSettingsPatchSchema.safeParse({ clearCommands: ['gemini'] }).success).toBe(false);
    const patch = generalSettingsPatchSchema.parse({ commands: { dsh: 'dsh --profile acp' } });
    expect(patch.commands).toEqual({ dsh: 'dsh --profile acp' });
  });

  it('rejects unknown providers, bad versions and out-of-range enums', () => {
    expect(llmProviderIdSchema.safeParse('gemini').success).toBe(false);
    expect(generalSettingsViewSchema.safeParse({ ...general, version: 2 }).success).toBe(false);
    expect(
      generalSettingsViewSchema.safeParse({
        ...general,
        providers: [{ ...provider, id: 'gemini' }],
      }).success,
    ).toBe(false);
    expect(llmProviderSchema.safeParse({ ...provider, source: 'path' }).success).toBe(false);
    expect(projectSettingsViewSchema.safeParse({ ...project, defaultTrust: 'auto-all' }).success).toBe(false);
    expect(projectSettingsViewSchema.safeParse({ ...project, dataSource: 'remote' }).success).toBe(false);
  });

  it('accepts partial patches and strips unknown keys', () => {
    const patch = generalSettingsPatchSchema.parse({
      defaultAgent: 'codex',
      commands: { claude: 'claude -p --verbose' },
      unrelated: true,
    });
    expect(patch).toEqual({
      defaultAgent: 'codex',
      commands: { claude: 'claude -p --verbose' },
    });
    expect(generalSettingsPatchSchema.parse({ defaultAgent: null }).defaultAgent).toBeNull();
    expect(generalSettingsPatchSchema.parse({ theme: 'badetitou-light' }).theme).toBe(
      'badetitou-light',
    );
    expect(generalSettingsPatchSchema.parse({ railPosition: 'right' }).railPosition).toBe('right');
    expect(generalSettingsPatchSchema.parse({ changesViewMode: 'tree' }).changesViewMode).toBe(
      'tree',
    );
    expect(generalSettingsPatchSchema.safeParse({ changesViewMode: 'grid' }).success).toBe(false);
    expect(generalSettingsPatchSchema.parse({ sessionTracing: false }).sessionTracing).toBe(false);
    expect(
      generalSettingsPatchSchema.parse({ cleanupClosedIssueBranches: false }).cleanupClosedIssueBranches,
    ).toBe(false);
    expect(
      generalSettingsPatchSchema.parse({ captureContent: ['tool-args'] }).captureContent,
    ).toEqual(['tool-args']);
    expect(generalSettingsPatchSchema.safeParse({ captureContent: ['all'] }).success).toBe(false);
    expect(generalSettingsPatchSchema.parse({}).sessionTracing).toBeUndefined();
    expect(generalSettingsPatchSchema.safeParse({ railPosition: 'top' }).success).toBe(false);
    expect(generalSettingsPatchSchema.safeParse({ theme: 'unknown' }).success).toBe(false);
    expect(generalSettingsPatchSchema.parse({}).commands).toBeUndefined();
    expect(
      generalSettingsPatchSchema.safeParse({ commands: { gemini: 'gemini' } }).success,
    ).toBe(false);
    expect(generalSettingsPatchSchema.safeParse({ defaultAgent: 7 }).success).toBe(false);
  });

  it('lists the registry agents and the default agent, older servers omit both', () => {
    const view = generalSettingsViewSchema.parse({
      ...general,
      defaultAgent: 'claude-code',
      agents: [
        { id: 'claude-code', label: 'Claude Code CLI', provider: 'claude' },
        { id: 'extra-agent', label: 'Extra' },
      ],
    });
    expect(view.defaultAgent).toBe('claude-code');
    expect(view.agents.map((agent) => agent.provider)).toEqual(['claude', null]);
    const older = generalSettingsViewSchema.parse(general);
    expect(older.agents).toEqual([]);
    expect(older.defaultAgent).toBeNull();
  });
});

describe('theme contract (ported from fluid)', () => {
  const tokens = {
    primary: '#3b82f6',
    surface: '#ffffff',
    surfaceCard: '#f9fafb',
    surfaceElevated: '#ffffff',
    border: '#d1d5db',
    borderSubtle: '#e5e7eb',
    ink: '#111827',
    inkSecondary: '#374151',
    inkMuted: '#6b7280',
    link: '#1d4ed8',
    selected: '#f3f4f6',
  };

  it('exposes the six stable machine-level theme ids', () => {
    expect(themeIdSchema.options).toEqual([
      'fluid-dark',
      'badetitou-light',
      'badetitou-dark',
      'solarized-light',
      'solarized-dark',
      'high-contrast',
    ]);
  });

  it('validates colors without allowing url() or semicolon injection', () => {
    expect(themeTokensSchema.safeParse(tokens).success).toBe(true);
    expect(themeTokensSchema.safeParse({ ...tokens, primary: 'url(http://x)' }).success).toBe(false);
    expect(themeTokensSchema.safeParse({ ...tokens, primary: 'red; x' }).success).toBe(false);
  });
});
