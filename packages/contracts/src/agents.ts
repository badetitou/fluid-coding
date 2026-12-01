import { z } from 'zod';
import { trustModeSchema } from './trust';

// Mirrors fluid_core::plugins::{agent, narrative, edit, registry}. Rust structs own the wire
// shape; zod validates untrusted input at the CLI / HTTP boundary only.

const nonBlank = z.string().refine((value) => value.trim().length > 0, 'must not be blank');

export const agentTrustModeSchema = trustModeSchema;
export type AgentTrustMode = z.infer<typeof agentTrustModeSchema>;

export const pluginKindSchema = z.enum(['agent', 'language', 'narrative', 'editor', 'forge']);
export type PluginKind = z.infer<typeof pluginKindSchema>;

/** Mirrors fluid_core::plugins::registry::{PluginRuntime, PluginHost, PluginPermission}. */
export const pluginRuntimeSchema = z
  .enum(['web', 'wasm', 'native', 'process'])
  .default('native');
export type PluginRuntime = z.infer<typeof pluginRuntimeSchema>;

export const pluginHostSchema = z.enum(['web', 'server', 'both']).default('server');
export type PluginHost = z.infer<typeof pluginHostSchema>;

export const pluginPermissionSchema = z.enum([
  'workspace:read',
  'workspace:write',
  'tasks:read',
  'network:out',
  'process:spawn',
  'forge:read',
  'forge:write',
]);
export type PluginPermission = z.infer<typeof pluginPermissionSchema>;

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
});
export type PluginManifest = z.infer<typeof pluginManifestSchema>;

export const patchHunkSchema = z.object({
  oldStart: z.number().int().min(1),
  oldLines: z.array(z.string()),
  newLines: z.array(z.string()),
});
export type PatchHunk = z.infer<typeof patchHunkSchema>;

export const filePatchSchema = z.object({
  path: nonBlank,
  hunks: z.array(patchHunkSchema),
  after: z.string().nullable().optional(),
});
export type FilePatch = z.infer<typeof filePatchSchema>;

export const patchProposalSchema = z.object({
  id: nonBlank,
  taskKey: nonBlank,
  files: z.array(filePatchSchema),
  summary: z.string(),
  baseCheckpoint: z.string().nullable().optional(),
});
export type PatchProposal = z.infer<typeof patchProposalSchema>;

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
export type AttachPathRequest = z.infer<typeof attachPathRequestSchema>;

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
  // Team id from `.fluid/teams.json`: the Fluid Agent runs the team's lead (ADR-0055); absent means one agent.
  team: nonBlank.optional(),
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
});

export const agentTranscriptSchema: z.ZodType<AgentTranscript> = z.lazy(() => z.object({
  messages: z.array(z.string()).default([]),
  tools: z.array(toolActivitySchema).default([]),
}));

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
});
export type ChatSessionSummary = z.infer<typeof chatSessionSummarySchema>;

export const chatSessionListSchema = z.array(chatSessionSummarySchema);
export const renameChatSessionSchema = z.object({ title: nonBlank });
export const deleteChatSessionResultSchema = z.object({ deleted: nonBlank });
export const clearChatSessionsResultSchema = z.object({ cleared: z.number().int().nonnegative() });

/** CLI output is untrusted before the adapter maps it to an AgentResponse. */
export const agentCliOutputSchema = agentResponseSchema.extend({
  checkpoint: z.boolean().default(false),
});
export type AgentCliOutput = z.infer<typeof agentCliOutputSchema>;

export const narrativeRequestSchema = z.object({
  facts: z.record(z.string(), z.unknown()),
  tone: z.string().default(''),
  maxWords: z.number().int().nonnegative().default(0),
});
export type NarrativeRequest = z.infer<typeof narrativeRequestSchema>;

export const narrativeResponseSchema = z.object({
  text: z.string().min(1),
  provider: nonBlank,
  model: nonBlank,
  deterministic: z.boolean().default(false),
});
export type NarrativeResponse = z.infer<typeof narrativeResponseSchema>;

/** Answer of `POST /api/agents/{id}/start`: the conversation the run writes into, at once. */
export const agentStartResponseSchema = z.object({
  conversationId: nonBlank,
  agent: nonBlank,
});
export type AgentStartResponse = z.infer<typeof agentStartResponseSchema>;

export const agentPluginsSchema = z.array(pluginManifestSchema);
export const narrativePluginsSchema = z.array(pluginManifestSchema);
