import {
  agentPluginsSchema,
  agentResponseSchema,
  agentRequestSchema,
  applyEditRequestSchema,
  applyEditResultSchema,
  checkpointListSchema,
  filePatchSchema,
  languageProviderManifestsSchema,
  languageQueryResultSchema,
  narrativePluginsSchema,
  narrativeResponseSchema,
  patchHunkSchema,
  patchProposalSchema,
  restoreCheckpointResultSchema,
  type AgentRequest,
  type AgentResponse,
  type AgentTrustMode,
  type LanguageProviderManifests,
  type NarrativeRequest,
  type NarrativeResponse,
  type ResolvedLanguageQuery,
} from '@fluid-coding/contracts';
import { mockEditorFiles } from '../mock/editorFiles';
import { languageFromPath, symbolsFromSource } from './editor';

function stableId(prefix: string, input: string): string {
  let hash = 7;
  for (let index = 0; index < input.length; index += 1) {
    hash = (hash * 31 + (input.charCodeAt(index) % 97)) % 100_003;
  }
  return `${prefix}-${hash.toString(36)}`;
}

export function mockAgentPlugins() {
  return agentPluginsSchema.parse([
    { id: 'fake', label: 'Fake agent', kind: 'agent', version: '0.1.0', capabilities: ['patches', 'local'] },
    { id: 'opencode', label: 'opencode', kind: 'agent', version: '0.1.0', capabilities: ['patches', 'cli'] },
    { id: 'claude-code', label: 'Claude Code', kind: 'agent', version: '0.1.0', capabilities: ['patches', 'cli'] },
  ]);
}

export function mockAgentResponse(input: AgentRequest): AgentResponse {
  const request = agentRequestSchema.parse(input);
  const [target] = mockEditorFiles;
  if (!target) throw new Error('mock editor files are empty');
  const note = request.prompt.trim().slice(0, 64) || 'deterministic edit';
  const original = target.source.split('\n');
  const hunk = patchHunkSchema.parse({
    oldStart: 1,
    oldLines: original.slice(0, 2),
    newLines: [`// ${note}`, ...original.slice(0, 2)],
  });
  const file = filePatchSchema.parse({
    path: target.path,
    hunks: [hunk],
    after: [`// ${note}`, ...original].join('\n'),
  });
  const patch = patchProposalSchema.parse({
    id: stableId('edit', `${request.taskKey}:${request.prompt}`),
    taskKey: request.taskKey,
    summary: `Deterministic update: ${note}`,
    files: [file],
    baseCheckpoint: 'cp-demo',
  });
  return agentResponseSchema.parse({
    agent: 'fake',
    session: stableId('session', request.taskKey),
    patches: [patch],
    messages: [
      `Read ${target.path} from the local fixture.`,
      `Prepared one patch at trust \`${request.trust}\`.`,
    ],
    narrative: null,
  });
}

export function mockApplyEdit(id: string, trust: AgentTrustMode) {
  const parsed = applyEditRequestSchema.parse({ trust });
  if (parsed.trust === 'propose') {
    throw new Error('trust `propose` cannot apply edits; choose `edit` or `auto`');
  }
  return applyEditResultSchema.parse({
    checkpointId: stableId('cp', id),
    files: [mockEditorFiles[0]?.path ?? 'src/tags/applyTag.ts'],
  });
}

export function mockCheckpoints() {
  return checkpointListSchema.parse([
    {
      id: 'cp-demo',
      label: 'before demo',
      createdAt: '2026-01-01T00:00:00.000Z',
      files: mockEditorFiles.map((file) => file.path),
    },
  ]);
}

export function mockRestoreCheckpoint(id: string) {
  if (!id.startsWith('cp-')) throw new Error(`checkpoint ${id} not found`);
  return restoreCheckpointResultSchema.parse({ restored: mockEditorFiles.map((file) => file.path) });
}

export function mockLanguageProviders(): LanguageProviderManifests {
  return languageProviderManifestsSchema.parse([
    { id: 'typescript-static', label: 'TypeScript static', languages: ['typescript'], mode: 'static', capabilities: { symbols: true, relations: true, impact: true } },
    { id: 'javascript-static', label: 'JavaScript static', languages: ['javascript'], mode: 'static', capabilities: { symbols: true, relations: true } },
    { id: 'java-static', label: 'Java static', languages: ['java'], mode: 'static', capabilities: { symbols: true, relations: true, refactor: false } },
    { id: 'pharo-static', label: 'Pharo static', languages: ['pharo'], mode: 'static', capabilities: { symbols: true, relations: false, images: true } },
  ]);
}

export function mockLanguageQuery(query: ResolvedLanguageQuery) {
  const language = query.language ?? languageFromPath(query.path);
  const providerId =
    language === 'java'
      ? 'java-static'
      : language === 'pharo'
        ? 'pharo-static'
        : language === 'javascript'
          ? 'javascript-static'
          : 'typescript-static';
  return languageQueryResultSchema.parse({
    providerId,
    symbols: query.symbols ? symbolsFromSource(query.path, query.source) : [],
    relations: [],
  });
}

export function mockNarrativePlugins() {
  return narrativePluginsSchema.parse([
    { id: 'deterministic', label: 'Deterministic', kind: 'narrative', version: '0.1.0', capabilities: ['offline'] },
    { id: 'cli', label: 'LLM CLI', kind: 'narrative', version: '0.1.0', capabilities: ['cli'] },
  ]);
}

export function mockNarrative(request: NarrativeRequest): NarrativeResponse {
  const count = Object.keys(request.facts).length;
  const tone = request.tone.trim();
  const text = `${tone ? `${tone} · ` : ''}${count} fact group(s) considered. This narrative is illustrative enrichment, not evidence.`;
  return narrativeResponseSchema.parse({
    text,
    provider: 'deterministic',
    model: 'local-template',
    deterministic: true,
  });
}
