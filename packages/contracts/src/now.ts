import { z } from 'zod';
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

export const nowSchema = z.object({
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
    z.object({ field: z.enum(['currentAgent']), message: z.string() }),
  ),
});
export type Now = z.infer<typeof nowSchema>;
