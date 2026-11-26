import {
  agentPluginsSchema,
  forgeAccountResponseSchema,
  generalSettingsViewSchema,
  languageProviderManifestsSchema,
} from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import type { Session } from '../../mock/data';
import {
  activeSessionCount,
  agentFacts,
  detectedProviderCount,
  forgeFacts,
  languageFacts,
  llmFacts,
  visibleSessions,
} from './model';

const agents = agentPluginsSchema.parse([
  {
    id: 'fluid',
    label: 'Fluid Agent (selected provider)',
    kind: 'agent',
    version: '0.1.0',
    capabilities: ['run', 'patch'],
    runtime: 'process',
    host: 'server',
    entry: 'settings.general.selected',
    permissions: ['process:spawn', 'network:out'],
    slots: [],
    contractVersion: 1,
  },
  {
    id: 'fake',
    label: 'Fake agent (offline)',
    kind: 'agent',
    version: '0.1.0',
    runtime: 'native',
    host: 'server',
    entry: '',
    contractVersion: 1,
  },
]);

const languages = languageProviderManifestsSchema.parse([
  {
    id: 'pharo-static',
    label: 'Pharo (Tonel)',
    languages: ['pharo'],
    mode: 'static',
    capabilities: { symbols: true, relations: false, images: true },
    runtime: 'native',
    host: 'server',
    entry: '',
    permissions: [],
    slots: [],
    contractVersion: 1,
  },
  {
    id: 'typescript-static',
    label: 'TypeScript',
    languages: ['typescript', 'tsx'],
    mode: 'static',
    capabilities: { symbols: true, relations: true, writes: false },
    runtime: 'wasm',
    host: 'both',
    entry: '',
    contractVersion: 1,
  },
]);

const general = generalSettingsViewSchema.parse({
  version: 1,
  providers: [
    {
      id: 'claude',
      label: 'Claude',
      command: 'claude -p',
      detected: true,
      path: '/usr/local/bin/claude',
      source: 'default',
      models: ['invented-model-9'],
    },
    {
      id: 'codex',
      label: 'Codex',
      command: 'codex exec',
      detected: false,
      path: null,
      source: 'override',
    },
  ],
  selected: 'claude',
  effectiveCommand: 'claude -p',
});

const accounts = [
  forgeAccountResponseSchema.parse({
    id: 'forge-1',
    kind: 'github',
    label: 'GitHub',
    username: 'octocat',
    authMethod: 'oauth_device',
  }),
];

describe('agent tab model', () => {
  it('turns agent manifests into declared facts, never health guesses', () => {
    expect(agentFacts(agents)).toEqual([
      {
        id: 'fluid',
        label: 'Fluid Agent (selected provider)',
        kind: 'agent',
        group: 'agents',
        detail: 'v0.1.0 · process/server · entry settings.general.selected',
        meta: [
          'capabilities: run, patch',
          'permissions: process:spawn, network:out',
          'slots: none',
          'contract v1',
        ],
        selected: false,
      },
      {
        id: 'fake',
        label: 'Fake agent (offline)',
        kind: 'agent',
        group: 'agents',
        detail: 'v0.1.0 · native/server',
        meta: [
          'capabilities: none declared',
          'permissions: none declared',
          'slots: none',
          'contract v1',
        ],
        selected: false,
      },
    ]);
  });

  it('describes Pharo as a static Tonel provider without probing a live image', () => {
    const facts = languageFacts(languages);
    expect(facts[0]?.detail).toBe('static Tonel provider');
    expect(facts[0]?.meta).toEqual([
      'languages: pharo',
      'capabilities: symbols, images',
      'native/server · contract v1',
    ]);
    expect(facts[1]?.detail).toBe('static provider');
    expect(facts[1]?.meta).toContain('capabilities: symbols, relations');
    expect(JSON.stringify(facts)).not.toContain('running');
    expect(JSON.stringify(facts)).not.toContain('stopped');
  });

  it('reports detected and path from General settings without model names', () => {
    const facts = llmFacts(general);
    expect(facts.map((fact) => fact.detail)).toEqual([
      'Detected on this machine',
      'Not found on this machine',
    ]);
    expect(facts[0]?.meta).toEqual(['source: default', 'path: /usr/local/bin/claude']);
    expect(facts[1]?.meta).toEqual(['source: override', 'no path recorded']);
    expect(facts[0]?.selected).toBe(true);
    expect(facts[1]?.selected).toBe(false);
    expect(JSON.stringify(facts)).not.toContain('invented-model-9');
    expect(llmFacts(null)).toEqual([]);
  });

  it('keeps forge facts token-free and counts real session/provider facts', () => {
    expect(forgeFacts(accounts)).toEqual([
      { kind: 'github', label: 'GitHub', username: 'octocat', authMethod: 'oauth_device' },
    ]);
    const sessions: Session[] = [
      { id: 's1', provider: 'fake', model: null, title: 'a', status: 'review', files: 1, additions: null, deletions: null, note: '' },
      { id: 's2', provider: 'fake', model: null, title: 'b', status: 'idle', files: 1, additions: null, deletions: null, note: '' },
    ];
    expect(activeSessionCount(sessions)).toBe(1);
    expect(detectedProviderCount(general)).toBe(1);
    expect(detectedProviderCount(null)).toBe(0);
  });
});

describe('visibleSessions', () => {
  it('hides only the forgotten sessions and keeps the order of the rest', () => {
    const sessions = [{ id: 'a' }, { id: 'b' }, { id: 'c' }];
    expect(visibleSessions(sessions, new Set(['b']))).toEqual([{ id: 'a' }, { id: 'c' }]);
    expect(visibleSessions(sessions, new Set())).toEqual(sessions);
    expect(sessions).toHaveLength(3);
  });
});
