import { z } from 'zod';
import { costSchema } from './cost';
import { tokenUsageSchema } from './session-graph';
import { trustModeSchema } from './trust';

// Mirrors fluid_core::plugins::{agent, edit, registry}. Rust structs own the wire
// shape; zod validates untrusted input at the CLI / HTTP boundary only.

const nonBlank = z.string().refine((value) => value.trim().length > 0, 'must not be blank');

export const agentTrustModeSchema = trustModeSchema;
export type AgentTrustMode = z.infer<typeof agentTrustModeSchema>;

/** The kernel's six ports (ADR-0064). A plugin's kind is the port it implements. */
export const pluginKindSchema = z.enum([
  'workspace',
  'analysis',
  'view',
  'agent',
  'forge',
  'tools',
]);
export type PluginKind = z.infer<typeof pluginKindSchema>;

/** Mirrors fluid_core::plugins::registry::{PluginRuntime, PluginHost, PluginPermission}. */
export const pluginRuntimeSchema = z
  .enum(['web', 'wasm', 'native', 'process'])
  .default('native');

export const pluginHostSchema = z.enum(['web', 'server', 'both']).default('server');

const pluginPermissionSchema = z.enum([
  'workspace:read',
  'workspace:write',
  'tasks:read',
  'network:out',
  'process:spawn',
  'forge:read',
  'forge:write',
]);

const unique = <T>(values: readonly T[]): boolean => new Set(values).size === values.length;
export const pluginSlotsSchema = z
  .array(nonBlank)
  .refine(unique, 'must contain unique, non-blank values');
export const pluginPermissionsSchema = z
  .array(pluginPermissionSchema)
  .refine(unique, 'must not grant the same permission twice');
export const contractVersionSchema = z.number().int().positive().default(1);
/** An absent entry is fine; a present entry must name a real module or executable. */
export const pluginEntrySchema = z
  .string()
  .refine((value) => value.length === 0 || value.trim().length > 0, 'must not be blank')
  .default('');

export const pluginManifestSchema = z.object({
  id: nonBlank,
  label: nonBlank,
  kind: pluginKindSchema,
  version: nonBlank,
  capabilities: z.array(z.string()).default([]),
  config: z.record(z.string(), z.unknown()).nullable().optional(),
  runtime: pluginRuntimeSchema,
  host: pluginHostSchema,
  entry: pluginEntrySchema,
  permissions: pluginPermissionsSchema.default([]),
  slots: pluginSlotsSchema.default([]),
  contractVersion: contractVersionSchema,
  /** Entity sections the plugin contributes to /api/inspect (ADR-0067). */
  inspect: z
    .object({
      sections: z.array(
        z.object({ id: nonBlank, title: nonBlank, kinds: z.array(nonBlank).min(1).optional() }),
      ),
    })
    .optional(),
});
export type PluginManifest = z.infer<typeof pluginManifestSchema>;

const patchHunkSchema = z.object({
  oldStart: z.number().int().min(1),
  oldLines: z.array(z.string()),
  newLines: z.array(z.string()),
});

const filePatchSchema = z.object({
  path: nonBlank,
  hunks: z.array(patchHunkSchema),
  after: z.string().nullable().optional(),
});

const patchProposalSchema = z.object({
  id: nonBlank,
  taskKey: nonBlank,
  files: z.array(filePatchSchema),
  summary: z.string(),
});

/** Mirrors fluid_core::attachments::AttachmentRef (ADR-0049): a reference, never a copy. */
export const attachmentStatusSchema = z.enum(['ready', 'unsupported', 'missing', 'unreadable']);
export type AttachmentStatus = z.infer<typeof attachmentStatusSchema>;

export const attachmentRefSchema = z.object({
  id: nonBlank,
  name: nonBlank,
  absolutePath: nonBlank,
  mediaType: nonBlank,
  sizeBytes: z.number().int().nonnegative().optional(),
  modifiedAt: nonBlank.optional(),
  status: attachmentStatusSchema.optional(),
});
export type AttachmentRef = z.infer<typeof attachmentRefSchema>;

/** Body of `POST /agents/attachments`: the absolute path the user picked (ADR-0049). */
export const attachPathRequestSchema = z.object({ path: nonBlank });

export const agentRequestSchema = z.object({
  conversationId: nonBlank.optional(),
  taskKey: nonBlank,
  prompt: z.string(),
  trust: agentTrustModeSchema.default('task'),
  files: z.array(nonBlank).default([]),
  brief: z.record(z.string(), z.unknown()).nullable().optional(),
  // Model chosen in the chat selector for this run; absent means the saved provider command.
  model: nonBlank.optional(),
  // External files the message refers to by path; absent or empty for a plain message.
  attachments: z.array(attachmentRefSchema).max(10).default([]),
});
export type AgentRequest = z.infer<typeof agentRequestSchema>;

export const agentResponseSchema = z.object({
  agent: nonBlank,
  session: nonBlank,
  patches: z.array(patchProposalSchema).default([]),
  messages: z.array(z.string()).default([]),
  narrative: z.string().nullable().optional(),
});
export type AgentResponse = z.infer<typeof agentResponseSchema>;

/** Answer of `POST /agents/runs/{conversationId}/stop`: false when no run was in flight for it. */
export const agentRunStopSchema = z.object({ stopped: z.boolean() });
export type AgentRunStop = z.infer<typeof agentRunStopSchema>;

/** Mirrors fluid_core::ToolStatus. */
export const toolStatusSchema = z.enum(['running', 'done', 'failed']);
export type ToolStatus = z.infer<typeof toolStatusSchema>;

/** Mirrors fluid_core::AgentQuestionOption. */
export const agentQuestionOptionSchema = z.object({
  value: nonBlank,
  label: nonBlank,
  description: z.string().default(''),
});
export type AgentQuestionOption = z.infer<typeof agentQuestionOptionSchema>;

/** Mirrors fluid_core::AgentQuestionItem: one question, answered under `key`. */
export const agentQuestionItemSchema = z.object({
  key: nonBlank,
  header: z.string().default(''),
  question: z.string().default(''),
  options: z.array(agentQuestionOptionSchema).default([]),
  multiple: z.boolean().default(false),
  custom: z.boolean().default(false),
});
export type AgentQuestionItem = z.infer<typeof agentQuestionItemSchema>;

/** Mirrors fluid_core::AgentQuestion: a question an agent asks while its run waits (ADR-0044). */
export const agentQuestionSchema = z.object({
  id: nonBlank,
  items: z.array(agentQuestionItemSchema),
});
export type AgentQuestion = z.infer<typeof agentQuestionSchema>;

/** Mirrors fluid_core::AnswerValue: one value, or a list for a multiple choice. */
export const answerValueSchema = z.union([z.string(), z.array(z.string())]);
export type AnswerValue = z.infer<typeof answerValueSchema>;

/** Mirrors fluid_core::QuestionAnswer: the dock's answer to the open question `questionId`. */
export const questionAnswerSchema = z.object({
  questionId: nonBlank,
  answer: z.record(z.string(), answerValueSchema),
});
export type QuestionAnswer = z.infer<typeof questionAnswerSchema>;

/** Answer of `POST /agents/runs/{conversationId}/answer`: false when the run no longer waits for it. */
export const answerQuestionResponseSchema = z.object({ answered: z.boolean() });
export type AnswerQuestionResponse = z.infer<typeof answerQuestionResponseSchema>;

/** Mirrors fluid_core::ToolActivity: one tool call an agent made during a run. */
export interface ToolActivity {
  id: string;
  name: string;
  summary: string;
  status: ToolStatus;
  output?: string | null;
  /** What a sub-agent did under this call; absent for an ordinary tool. */
  run?: AgentTranscript | null;
  /** Text segments that came before this call in its transcript; the call is shown after them. */
  position?: number;
  /** The question this call asks the user, while the run waits for the answer. */
  question?: AgentQuestion | null;
  /** When the server first saw the call (RFC 3339); absent for older records. */
  at?: string | null;
  /** When the provider reported the call ended (RFC 3339); absent unless it gave one. */
  endedAt?: string | null;
}

/** Mirrors fluid_core::AgentTranscript: the text and tool calls of one run, or of one sub-agent. */
export interface AgentTranscript {
  messages: string[];
  tools: ToolActivity[];
}

export const toolActivitySchema: z.ZodType<ToolActivity> = z.object({
  id: nonBlank,
  name: nonBlank,
  summary: z.string().default(''),
  status: toolStatusSchema,
  output: z.string().nullable().optional(),
  run: z.lazy(() => agentTranscriptSchema).nullable().optional(),
  position: z.number().int().nonnegative().default(0),
  question: agentQuestionSchema.nullable().optional(),
  at: z.string().nullable().optional(),
  endedAt: z.string().nullable().optional(),
});

export const agentTranscriptSchema: z.ZodType<AgentTranscript> = z.lazy(() => z.object({
  messages: z.array(z.string()).default([]),
  tools: z.array(toolActivitySchema).default([]),
}));

export const contextUsageSchema = z.object({
  used: z.number().int().nonnegative(),
  size: z.number().int().nonnegative(),
});
export type ContextUsage = z.infer<typeof contextUsageSchema>;

export const chatTurnSchema = z.object({
  prompt: z.string(),
  // Blank only while `pending`: a background run has no agent session until it settles.
  agentSession: z.string(),
  messages: z.array(z.string()),
  patches: z.array(patchProposalSchema),
  narrative: z.string().nullable(),
  createdAt: nonBlank,
  pending: z.boolean().default(false),
  tools: z.array(toolActivitySchema).default([]),
  // External files the message referred to, with the status the run saw (ADR-0049).
  attachments: z.array(attachmentRefSchema).default([]),
  // How full the agent's context was when the run ended; absent when the agent reports none.
  context: contextUsageSchema.optional(),
  // The model the run asked for; absent when the provider ran on its default (#330).
  model: z.string().optional(),
  // Tokens the settled run used, and when it started and ended (#369). Each is absent when the agent
  // reported none, while the turn is pending, and for a turn stored before they were recorded.
  usage: tokenUsageSchema.optional(),
  startedAt: z.string().optional(),
  endedAt: z.string().optional(),
  // Additive estimate from the active price table; absent when the turn cannot be priced (#376).
  cost: costSchema.optional(),
});
export type ChatTurn = z.infer<typeof chatTurnSchema>;

export const chatSessionSchema = z.object({
  id: nonBlank,
  title: z.string(),
  createdAt: nonBlank,
  updatedAt: nonBlank,
  taskKey: nonBlank,
  agent: nonBlank,
  trust: agentTrustModeSchema,
  turns: z.array(chatTurnSchema),
});
export type ChatSession = z.infer<typeof chatSessionSchema>;

/** Mirrors `ChatRunState` in `fluid-core`: where a conversation's agent run stands (#207). */
export const chatRunStateSchema = z.enum(['idle', 'running', 'waiting', 'failed']);
export type ChatRunState = z.infer<typeof chatRunStateSchema>;

/** Mirrors `ToolCounts` in `fluid-core`: tool calls of the last run (#330). */
export const toolCountsSchema = z.object({
  total: z.number().int().nonnegative().default(0),
  searches: z.number().int().nonnegative().default(0),
  edits: z.number().int().nonnegative().default(0),
});
export type ToolCounts = z.infer<typeof toolCountsSchema>;

/** Mirrors `StepKind` in `fluid-core`: reads and lookups, file changes and commands, the rest. */
export const runStepKindSchema = z.enum(['search', 'edit', 'other']).catch('other');
export type RunStepKind = z.infer<typeof runStepKindSchema>;

/** Mirrors `RunStep` in `fluid-core`: one tool call of the last run's timeline. */
export const runStepSchema = z.object({
  label: z.string().catch(''),
  // An unreadable time shows no age; it never rejects the whole list.
  at: z.string().catch(''),
  kind: runStepKindSchema.default('other'),
});
export type RunStep = z.infer<typeof runStepSchema>;

export const chatSessionSummarySchema = chatSessionSchema.pick({
  id: true,
  title: true,
  updatedAt: true,
  taskKey: true,
  agent: true,
}).extend({
  turnCount: z.number().int().nonnegative(),
  // Derived server-side from the last turn: no per-conversation load needed in a history list.
  running: z.boolean(),
  // Computed server-side too; absent in an older server's answer, which then shows no pill.
  runState: chatRunStateSchema.default('idle'),
  // The end of the last message (empty when none), for a row that shows the run as it writes.
  lastMessageTail: z.string().default(''),
  // When the last turn started; absent with no turn.
  lastRunStartedAt: nonBlank.optional(),
  // Derived server-side from the last turn (#330); absent in an older server's answer.
  // A blank or non-string model is dropped, not an error.
  lastRunModel: z.preprocess((model) => (typeof model === 'string' && model.trim() ? model : undefined), z.string().optional()),
  lastRunTools: toolCountsSchema.default({ total: 0, searches: 0, edits: 0 }),
  // The last few tool calls of the last run, newest last.
  lastRunSteps: z.array(runStepSchema).default([]),
});
export type ChatSessionSummary = z.infer<typeof chatSessionSummarySchema>;

export const chatSessionListSchema = z.array(chatSessionSummarySchema);
export const renameChatSessionSchema = z.object({ title: nonBlank });
export const deleteChatSessionResultSchema = z.object({ deleted: nonBlank });
export const clearChatSessionsResultSchema = z.object({ cleared: z.number().int().nonnegative() });

/** CLI output is untrusted before the adapter maps it to an AgentResponse. */
export const agentCliOutputSchema = agentResponseSchema;
export type AgentCliOutput = z.infer<typeof agentCliOutputSchema>;

/** Answer of `POST /api/agents/{id}/start`: the conversation the run writes into, at once. */
export const agentStartResponseSchema = z.object({
  conversationId: nonBlank,
  agent: nonBlank,
});
export type AgentStartResponse = z.infer<typeof agentStartResponseSchema>;

export const agentPluginsSchema = z.array(pluginManifestSchema);
