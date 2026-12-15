import { z } from 'zod';

import { agentQuestionSchema, attachmentRefSchema } from './agents';

// Tasks are the bridge between code, agents and the project board. The wire shape is owned by
// Rust (`fluid-core`); these schemas validate it at the web/MCP boundary.

export const taskSourceSchema = z.enum(['local', 'github', 'gitlab']);
export type TaskSource = z.infer<typeof taskSourceSchema>;

export const taskStatusSchema = z.enum(['todo', 'in_progress', 'in_review', 'done', 'archived']);
export type TaskStatus = z.infer<typeof taskStatusSchema>;

export const taskStatusLabels: Record<TaskStatus, string> = {
  todo: 'Todo',
  in_progress: 'In Progress',
  in_review: 'In Review',
  done: 'Done',
  archived: 'Archived',
};

export const taskLinksSchema = z.object({
  changes: z.array(z.string()).default([]),
  pullRequests: z.array(z.string()).default([]),
});
export type TaskLinks = z.infer<typeof taskLinksSchema>;

/** One sub-task as its parent lists it (derived by Rust from the `parent` links). */
export const taskChildSchema = z.object({
  key: z.string().min(1),
  number: z.number().int().positive().optional(),
  title: z.string().min(1),
  status: taskStatusSchema,
});
export type TaskChild = z.infer<typeof taskChildSchema>;

/** Progress of a parent: `total` is the real count even when `childItems` is capped. */
export const childCountsSchema = z.object({
  total: z.number().int().nonnegative(),
  done: z.number().int().nonnegative(),
  inProgress: z.number().int().nonnegative(),
});
export type ChildCounts = z.infer<typeof childCountsSchema>;

/** How a parent drives its sub-tasks (ADR-0083). A missing field means `off` (the server omits it when off). */
export const orchestrationSchema = z.enum(['off', 'stacked']);
export type Orchestration = z.infer<typeof orchestrationSchema>;

export const taskSchema = z.object({
  version: z.literal(1),
  /** `local:12`, `github:owner/repo#12` or `gitlab:host/group/project#3`. */
  key: z.string().min(1),
  source: taskSourceSchema,
  number: z.number().int().positive().optional(),
  title: z.string().min(1),
  body: z.string().default(''),
  status: taskStatusSchema.default('todo'),
  parent: z.string().optional(),
  children: z.array(z.string()).default([]),
  labels: z.array(z.string()).default([]),
  assignees: z.array(z.string()).default([]),
  milestone: z.string().optional(),
  branch: z.string().optional(),
  remoteUrl: z.string().optional(),
  remoteKey: z.string().optional(),
  autowork: z.boolean().default(false),
  orchestration: orchestrationSchema.optional(),
  createdAt: z.string().min(1),
  updatedAt: z.string().min(1),
  links: taskLinksSchema.default({ changes: [], pullRequests: [] }),
  /** Derived by Rust in API responses (#150): sub-tasks by number, capped; see `childCounts.total`. */
  childItems: z.array(taskChildSchema).optional(),
  childCounts: childCountsSchema.optional(),
  /** On a sub-task: its parent's title and status, so the chip needs no lookup. */
  parentTitle: z.string().optional(),
  parentStatus: taskStatusSchema.optional(),
});
export type Task = z.infer<typeof taskSchema>;

/** What closing a forge issue did to its worktree and branch (#391). `null` when there was nothing to clean up. */
export const branchCleanupSchema = z.discriminatedUnion('kind', [
  z.object({ kind: z.literal('removed'), branch: z.string() }),
  z.object({ kind: z.literal('kept'), branch: z.string(), reasons: z.array(z.string()) }),
  z.object({ kind: z.literal('failed'), branch: z.string(), message: z.string() }),
]);
export type BranchCleanup = z.infer<typeof branchCleanupSchema>;

/** `POST /api/tasks/{key}/archive`: the task, and what the forge close did to its branch. */
export const archiveTaskResponseSchema = z.object({
  task: taskSchema,
  branchCleanup: branchCleanupSchema.nullable(),
});
export type ArchiveTaskResponse = z.infer<typeof archiveTaskResponseSchema>;

/** A problem found reading local issue files; served by `GET /api/tasks/warnings`. */
export const taskWarningSchema = z.object({
  /** Repo-relative path of the offending file. */
  path: z.string().min(1),
  message: z.string().min(1),
});
export type TaskWarning = z.infer<typeof taskWarningSchema>;

/** `auto` lets the server send the issue to the connected forge of the active repo. */
export const taskDraftSourceSchema = z.enum(['auto', 'local', 'github', 'gitlab']);
export type TaskDraftSource = z.infer<typeof taskDraftSourceSchema>;

export const taskDraftSchema = z.object({
  title: z.string().min(1),
  body: z.string().default(''),
  source: taskDraftSourceSchema.default('auto'),
  parent: z.string().optional(),
  labels: z.array(z.string()).default([]),
  milestone: z.string().optional(),
});
export type TaskDraft = z.infer<typeof taskDraftSchema>;

export const taskPatchSchema = z.object({
  title: z.string().min(1).optional(),
  body: z.string().optional(),
  status: taskStatusSchema.optional(),
  labels: z.array(z.string()).optional(),
  milestone: z.string().optional(),
  branch: z.string().optional(),
  autowork: z.boolean().optional(),
  orchestration: orchestrationSchema.optional(),
});
export type TaskPatch = z.infer<typeof taskPatchSchema>;

export const taskCapabilitiesSchema = z.object({
  read: z.boolean().default(false),
  create: z.boolean().default(false),
  update: z.boolean().default(false),
  moveStatus: z.boolean().default(false),
  subTasks: z.boolean().default(false),
  board: z.boolean().default(false),
  milestone: z.boolean().default(false),
  pullRequests: z.boolean().default(false),
});
export type TaskCapabilities = z.infer<typeof taskCapabilitiesSchema>;

export const taskProviderManifestSchema = z.object({
  id: z.string().min(1),
  label: z.string().min(1),
  kind: z.enum(['local', 'github', 'gitlab']),
  capabilities: taskCapabilitiesSchema,
  config: z.unknown().optional(),
});
export type TaskProviderManifest = z.infer<typeof taskProviderManifestSchema>;

export const acceptanceItemSchema = z.object({
  text: z.string().min(1),
  done: z.boolean(),
});
export type AcceptanceItem = z.infer<typeof acceptanceItemSchema>;

export const taskBriefSchema = z.object({
  key: z.string().min(1),
  shortId: z.string().min(1),
  title: z.string().min(1),
  status: z.string().min(1),
  context: z.string(),
  acceptance: z.array(acceptanceItemSchema),
  outOfScope: z.string(),
  branch: z.string().min(1),
  commitFooter: z.string().min(1),
  filesToRead: z.array(z.string()),
  commands: z.array(z.string()),
  rules: z.array(z.string()),
  baseBranch: z.string().min(1).optional(),
});
export type TaskBrief = z.infer<typeof taskBriefSchema>;

export const taskContextSchema = z.object({
  filesToRead: z.array(z.string()).default([]),
  commands: z.array(z.string()).default([]),
  rules: z.array(z.string()).default([]),
});
export type TaskContext = z.infer<typeof taskContextSchema>;

/** Query string sent to `/api/tasks`; arrays are comma-separated. */
export function taskQuery(params: {
  statuses?: TaskStatus[];
  source?: TaskSource;
  labels?: string[];
  milestone?: string;
  parent?: string;
  search?: string;
  limit?: number;
  offset?: number;
}): string {
  const search = new URLSearchParams();
  if (params.statuses?.length) search.set('statuses', params.statuses.join(','));
  if (params.source) search.set('source', params.source);
  if (params.labels?.length) search.set('labels', params.labels.join(','));
  if (params.milestone) search.set('milestone', params.milestone);
  if (params.parent) search.set('parent', params.parent);
  if (params.search) search.set('search', params.search);
  if (params.limit !== undefined) search.set('limit', String(params.limit));
  if (params.offset !== undefined) search.set('offset', String(params.offset));
  const query = search.toString();
  return query ? `?${query}` : '';
}

/** Path segments are percent-encoded: task keys contain `:` and `#`. */
export const taskPath = (key: string): string => encodeURIComponent(key);

/**
 * `POST /api/tasks/{key}/start`: the task's isolated worktree and the conversation the Fluid Agent
 * run writes. The run continues in the background; the conversation's last turn is `pending` until
 * it settles. `created` describes the branch, `reused` an existing worktree for that branch.
 */
export const startTaskResponseSchema = z.object({
  branch: z.string().min(1),
  created: z.boolean(),
  reused: z.boolean(),
  worktree: z.string().min(1),
  conversationId: z.string().min(1),
  agent: z.string().min(1),
});
export type StartTaskResponse = z.infer<typeof startTaskResponseSchema>;

/** The board columns that run an action when a card is dropped on them (#98). `todo` is not one. */
export const taskDropColumnSchema = z.enum(['doing', 'review', 'done']);
export type TaskDropColumn = z.infer<typeof taskDropColumnSchema>;

/**
 * Body of `POST /api/tasks/{key}/drop`. The handoff context is sent only for a start, and matches the
 * brief query of `POST /api/tasks/{key}/start`.
 */
export const taskDropRequestSchema = z.object({
  column: taskDropColumnSchema,
  files: z.array(z.string()).default([]),
  commands: z.array(z.string()).default([]),
  rules: z.array(z.string()).default([]),
});
export type TaskDropRequest = z.infer<typeof taskDropRequestSchema>;

/**
 * The action the drop ran and the task after it. `started` is set when work started, and
 * `reviewBranch` when the user was moved into that branch's worktree.
 */
export const taskDropResponseSchema = z.object({
  action: z.enum(['none', 'start', 'orchestrate', 'review', 'merge']),
  task: taskSchema,
  started: startTaskResponseSchema.optional(),
  reviewBranch: z.string().min(1).optional(),
  /** Sub-tasks still open when the task moved to Done. The server does not cascade (#150). */
  openChildren: z.number().int().positive().optional(),
  /** On a stacked parent: the child that started, or why none did (ADR-0083). */
  orchestration: z
    .object({
      parent: z.string().min(1),
      child: z.string().min(1).optional(),
      idle: z.enum(['no_children', 'busy', 'finished', 'blocked']).optional(),
      message: z.string().optional(),
    })
    .optional(),
});
export type TaskDropResponse = z.infer<typeof taskDropResponseSchema>;

/** Body of `POST /api/tasks/{key}/comment`: a reviewer's comment sent back to the agent (step 5.1). */
export const taskCommentRequestSchema = z.object({ comment: z.string().trim().min(1) });
export type TaskCommentRequest = z.infer<typeof taskCommentRequestSchema>;

/** One turn of the task intake chat. The assistant turns are the agent's replies. */
export const taskIntakeMessageSchema = z.object({
  role: z.enum(['user', 'assistant']),
  content: z.string().min(1),
});
export type TaskIntakeMessage = z.infer<typeof taskIntakeMessageSchema>;

/** An issue the agent proposes, with optional sub-tasks. Titles are one line each. */
export const taskIntakeDraftSchema = z.object({
  title: z.string().min(1),
  body: z.string().default(''),
  subtasks: z.array(z.string().min(1)).default([]),
});
export type TaskIntakeDraft = z.infer<typeof taskIntakeDraftSchema>;

/**
 * One issue of a proposed set (#99). `ref` is a short id unique inside the set; `parent` names the
 * parent issue in the same set, and `related` names issues linked to this one without a parent.
 */
export const taskIntakeSetItemSchema = z.object({
  ref: z.string().min(1),
  title: z.string().min(1),
  body: z.string().default(''),
  parent: z.string().min(1).nullable().default(null),
  related: z.array(z.string().min(1)).default([]),
});
export type TaskIntakeSetItem = z.infer<typeof taskIntakeSetItemSchema>;

/**
 * `POST /api/tasks/intake`: the conversation so far, ending with the user's latest message. A
 * follow-up names the conversation its first message started, so the turns stay in one record.
 * `currentSet` is the set the user is reviewing, so the agent can edit it on this round.
 */
export const taskIntakeRequestSchema = z.object({
  messages: z.array(taskIntakeMessageSchema).min(1),
  conversationId: z.string().min(1).optional(),
  currentSet: z.array(taskIntakeSetItemSchema).default([]),
  attachments: z.array(attachmentRefSchema).max(10).default([]),
});
export type TaskIntakeRequest = z.infer<typeof taskIntakeRequestSchema>;

/** `POST /api/tasks/intake` starts a durable run and returns its conversation at once. */
export const taskIntakeStartSchema = z.object({
  conversationId: z.string().min(1),
  agent: z.string().min(1),
});
export type TaskIntakeStart = z.infer<typeof taskIntakeStartSchema>;

/** The zod mirror of the Rust question bounds: at most four items, 2–5 options, unique keys. */
export const taskIntakeQuestionSchema = agentQuestionSchema.superRefine((question, ctx) => {
  if (question.items.length === 0 || question.items.length > 4) {
    ctx.addIssue({ code: 'custom', message: 'a question needs 1 to 4 items' });
  }
  const keys = new Set<string>();
  question.items.forEach((item, itemIndex) => {
    if (keys.has(item.key)) {
      ctx.addIssue({ code: 'custom', path: ['items', itemIndex, 'key'], message: 'question item keys must be unique' });
    }
    keys.add(item.key);
    if (item.question.trim().length === 0) {
      ctx.addIssue({ code: 'custom', path: ['items', itemIndex, 'question'], message: 'an item needs a question' });
    }
    if (item.options.length < 2 || item.options.length > 5) {
      ctx.addIssue({ code: 'custom', path: ['items', itemIndex, 'options'], message: 'an item needs 2 to 5 options' });
    }
    const values = new Set<string>();
    item.options.forEach((option, optionIndex) => {
      if (values.has(option.value)) {
        ctx.addIssue({
          code: 'custom',
          path: ['items', itemIndex, 'options', optionIndex, 'value'],
          message: 'question option values must be unique',
        });
      }
      values.add(option.value);
    });
  });
});
export type TaskIntakeQuestion = z.infer<typeof taskIntakeQuestionSchema>;

/**
 * The agent's answer: a reply to show, and a draft once it has enough detail. `set` proposes several
 * linked issues instead of one `draft`; `questions` asks a choice before either is proposed. Each
 * reply carries the complete proposal of the round.
 */
export const taskIntakeReplySchema = z.object({
  reply: z.string().min(1),
  draft: taskIntakeDraftSchema.nullable(),
  set: z.array(taskIntakeSetItemSchema).nullable().default(null),
  /** Contract-based questions for intake; the same `AgentQuestion` shape ADR-0044 uses in the dock. */
  questions: z
    .array(taskIntakeQuestionSchema)
    .max(2)
    .superRefine((list, ctx) => {
      const ids = new Set<string>();
      list.forEach((question, index) => {
        if (ids.has(question.id)) {
          ctx.addIssue({
            code: 'custom',
            path: [index, 'id'],
            message: 'question ids must be unique',
          });
        }
        ids.add(question.id);
      });
    })
    .nullable()
    .default(null),
}).superRefine((reply, ctx) => {
  // Rust rejects this as "the agent proposed a question and a proposal together" (#111).
  if (reply.questions && reply.questions.length > 0 && (reply.draft !== null || (reply.set?.length ?? 0) > 0)) {
    ctx.addIssue({
      code: 'custom',
      path: ['questions'],
      message: 'a question turn cannot propose a draft or a set',
    });
  }
});
export type TaskIntakeReply = z.infer<typeof taskIntakeReplySchema>;
