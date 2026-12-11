import {
  agentPluginsSchema,
  agentResponseSchema,
  agentRequestSchema,
  applyEditRequestSchema,
  applyEditResultSchema,
  chatSessionListSchema,
  chatSessionSchema,
  filePatchSchema,
  patchHunkSchema,
  patchProposalSchema,
  type AgentRequest,
  type AgentResponse,
  type AgentTrustMode,
  type ChatSession,
} from '@fluid-coding/contracts';
import { mockEditorFiles } from '../mock/editorFiles';
import { mockSeedRuns } from '../mock/taskRuns';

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
    { id: 'opencode', label: 'opencode', kind: 'agent', version: '0.1.0', capabilities: ['patches', 'cli'] },
    { id: 'claude-code', label: 'Claude Code', kind: 'agent', version: '0.1.0', capabilities: ['patches', 'cli'] },
    { id: 'codex', label: 'Codex', kind: 'agent', version: '0.1.0', capabilities: ['patches', 'cli'] },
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
  });
  return agentResponseSchema.parse({
    agent: 'claude-code',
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
  const live = [...chatSessions.values()]
    .sort((left, right) => right.updatedAt.localeCompare(left.updatedAt))
    .map(({ id, title, updatedAt, taskKey, agent, turns }) => {
      const last = turns.at(-1);
      const running = last?.pending === true;
      return {
        id, title, updatedAt, taskKey, agent, turnCount: turns.length,
        running,
        runState: running ? 'running' : 'idle',
        lastMessageTail: last?.messages.at(-1)?.slice(-280) ?? '',
        ...(running && last ? { lastRunStartedAt: last.createdAt } : {}),
      };
    });
  const taken = new Set(live.map((session) => session.taskKey));
  return chatSessionListSchema.parse([...live, ...mockSeedRuns().filter((seed) => !taken.has(seed.taskKey))]);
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
    files: [mockEditorFiles[0]?.path ?? 'src/review/parse.ts'],
  });
}
