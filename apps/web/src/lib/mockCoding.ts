import {
  agentPluginsSchema,
  agentResponseSchema,
  agentRequestSchema,
  applyEditRequestSchema,
  applyEditResultSchema,
  checkpointListSchema,
  chatSessionListSchema,
  chatSessionSchema,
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
  type ChatSession,
  type LanguageProviderManifests,
  type NarrativeRequest,
  type NarrativeResponse,
  type ResolvedLanguageQuery,
} from '@fluid-coding/contracts';
import { mockEditorFiles } from '../mock/editorFiles';
import { languageFromPath, symbolsFromSource } from './editor';

const chatSessions = new Map<string, ChatSession>();

function stableId(prefix: string, input: string): string {
  let hash = 7;
  for (let index = 0; index < input.length; index += 1) {
    hash = (hash * 31 + (input.charCodeAt(index) % 97)) % 100_003;
  }
  return `${prefix}-${hash.toString(36)}`;
}

export function mockAgentPlugins() {
  return agentPluginsSchema.parse([
    { id: 'fluid', label: 'Fluid Agent (demo)', kind: 'agent', version: '0.1.0', capabilities: ['patches', 'local'] },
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
    agent: 'fluid',
    session: stableId('session', request.taskKey),
    patches: [patch],
    messages: [
      'Demo mode: no CLI was started; this patch comes from local fixtures.',
      `Read ${target.path} and prepared one patch at trust \`${request.trust}\`.`,
    ],
    narrative: null,
  });
}

export function mockRecordChatSession(provider: string, request: AgentRequest, response: AgentResponse): void {
  const id = request.conversationId ?? response.session;
  const now = new Date().toISOString();
  const current = chatSessions.get(id);
  const turn = { prompt: request.prompt, agentSession: response.session, messages: response.messages,
    patches: response.patches, narrative: response.narrative ?? null, createdAt: now };
  chatSessions.set(id, chatSessionSchema.parse(current ? {
    ...current, updatedAt: now, taskKey: request.taskKey, agent: provider, trust: request.trust,
    turns: [...current.turns, turn],
  } : {
    id, title: request.prompt.trim().split('\n')[0]?.slice(0, 80) || 'New conversation',
    createdAt: now, updatedAt: now, taskKey: request.taskKey, agent: provider,
    trust: request.trust, turns: [turn],
  }));
}

export function mockChatSessions() {
  return chatSessionListSchema.parse([...chatSessions.values()]
    .sort((left, right) => right.updatedAt.localeCompare(left.updatedAt))
    .map(({ id, title, updatedAt, taskKey, agent, turns }) =>
      ({
        id, title, updatedAt, taskKey, agent, turnCount: turns.length,
        running: turns.at(-1)?.pending === true,
        runState: turns.at(-1)?.pending === true ? 'running' : 'idle',
      })));
}

export function mockGetChatSession(id: string): ChatSession {
  const session = chatSessions.get(id);
  if (!session) throw new Error(`conversation ${id} not found`);
  return chatSessionSchema.parse(session);
}

export function mockRenameChatSession(id: string, title: string): ChatSession {
  const session = mockGetChatSession(id);
  const renamed = chatSessionSchema.parse({ ...session, title: title.trim().slice(0, 120) });
  chatSessions.set(id, renamed);
  return renamed;
}

export function mockDeleteChatSession(id: string): string {
  if (!chatSessions.delete(id)) throw new Error(`conversation ${id} not found`);
  return id;
}

export function mockApplyEdit(id: string, trust: AgentTrustMode) {
  const parsed = applyEditRequestSchema.parse({ trust });
  if (parsed.trust === 'task') {
    throw new Error('trust `task` cannot apply edits; choose `ask` or `auto`');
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
