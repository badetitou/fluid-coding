import { z } from 'zod';
import { costSchema } from './cost';
import { taskStatusSchema } from './tasks';
import { trustModeSchema } from './trust';

// `GET /api/now`: the Home aggregate. The wire shape is owned by Rust
// (`crates/fluid-server/src/routes/now.rs`); fixtures/contracts/now.json is shared with its tests.

/** A counted list: `count` is the full size, `items` is capped by the server. */
const queueSchema = <T extends z.ZodTypeAny>(item: T) =>
  z.object({ count: z.number().int().nonnegative(), items: z.array(item) });

/** `running`: the latest turn is still pending. `waiting`: its patch is still pending. `failed` is not emitted yet. */
export const nowAgentStatusSchema = z.enum(['running', 'waiting', 'done']);

export const nowAgentSchema = z.object({
  sessionId: z.string(),
  title: z.string(),
  provider: z.string(),
  taskKey: z.string(),
  status: nowAgentStatusSchema,
  turnCount: z.number().int().nonnegative(),
  trust: trustModeSchema,
  startedAt: z.string(),
  updatedAt: z.string(),
});

/** Where an agent run stands; `waiting` also covers a pending question or a patch awaiting review. */
export const fleetRunStateSchema = z.enum(['idle', 'running', 'waiting', 'failed']);

/** One chat session of the fleet. `model` is the model requested for the last turn, or the provider name when none was recorded. */
export const fleetAgentSchema = z.object({
  sessionId: z.string(),
  taskKey: z.string(),
  title: z.string(),
  model: z.string(),
  runState: fleetRunStateSchema,
  questionPending: z.boolean(),
  lastActivityAt: z.string(),
  /** Additive estimate of the last settled turn; absent when it cannot be priced (#376). */
  cost: costSchema.optional(),
});

export const nowCurrentTaskSchema = z.object({
  key: z.string(),
  title: z.string(),
  status: taskStatusSchema,
  milestone: z.string().nullable(),
  branch: z.string().nullable(),
  worktree: z.string().nullable(),
});

export const nowNextTaskSchema = z.object({
  key: z.string(),
  title: z.string(),
  source: z.enum(['local', 'github', 'gitlab']),
  milestone: z.string().nullable(),
  labels: z.array(z.string()),
  bodyExcerpt: z.string(),
  moreTodo: z.number().int().nonnegative(),
});

export const nowPendingPatchSchema = z.object({
  id: z.string(),
  taskKey: z.string(),
  branch: z.string().nullable(),
  summary: z.string(),
  fileCount: z.number().int().nonnegative(),
});

/**
 * One decision waiting on the user. `unblocks` is how many agent sessions it holds up; `since` is
 * when it started waiting. The server orders the list (most unblocked first, then oldest): the
 * client opens on the first item and never sorts or joins.
 */
export const needsYouItemSchema = z.discriminatedUnion('kind', [
  z.object({
    kind: z.literal('question'),
    sessionId: z.string(),
    taskKey: z.string(),
    title: z.string(),
    question: z.string(),
    unblocks: z.number().int().nonnegative(),
    since: z.string().nullable(),
  }),
  z.object({
    kind: z.literal('patch'),
    patchId: z.string(),
    taskKey: z.string(),
    summary: z.string(),
    fileCount: z.number().int().nonnegative(),
    unblocks: z.number().int().nonnegative(),
    since: z.string().nullable(),
  }),
  z.object({
    kind: z.literal('taskInReview'),
    taskKey: z.string(),
    title: z.string(),
    unblocks: z.number().int().nonnegative(),
    since: z.string().nullable(),
  }),
]);
export type NeedsYouItem = z.infer<typeof needsYouItemSchema>;

export const nowSchema = z.object({
  fleet: queueSchema(fleetAgentSchema),
  needsYou: queueSchema(needsYouItemSchema),
  currentAgent: nowAgentSchema.nullable(),
  currentTask: nowCurrentTaskSchema.nullable(),
  nextTask: nowNextTaskSchema.nullable(),
  toReview: z.object({ patches: queueSchema(nowPendingPatchSchema) }),
  reviewQueue: z.object({
    inReviewTasks: queueSchema(z.object({ key: z.string(), title: z.string() })),
  }),
  warnings: queueSchema(z.string()),
  /** One entry per source that failed to read; the other fields are still served. */
  errors: z.array(
    z.object({ field: z.enum(['currentAgent', 'fleet']), message: z.string() }),
  ),
});
export type Now = z.infer<typeof nowSchema>;
