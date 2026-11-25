import { z } from 'zod';
import { fileChangeSchema } from './change-brief';
import { entityKindSchema } from './code-graph';
import { tagAssignmentSchema, tagStatusSchema, tagValueSchema } from './tags';
import {
  taskBriefSchema,
  taskContextSchema,
  taskSchema,
  taskSourceSchema,
  taskStatusSchema,
} from './tasks';

// MCP tools exposed by fluid-coding to external agents (Claude Code, opencode,
// Codex) and to the in-app agent. Every tool has a zod input and output schema;
// the MCP server derives JSON Schema from them and the docs from the same source.

export const mcpToolNameSchema = z.enum([
  'get_matrix',
  'cell_symbols',
  'get_entity',
  'get_relations',
  'get_impact',
  'get_diff',
  'list_tags',
  'propose_tag',
  'list_tasks',
  'get_task',
  'task_brief',
]);
export type McpToolName = z.infer<typeof mcpToolNameSchema>;

export const getMatrixInputSchema = z.object({
  lens: z.string().optional(),
  ref: z.string().optional(),
});
export const getMatrixOutputSchema = z.object({
  generation: z.string(),
  layers: z.array(z.object({ id: z.string(), label: z.string(), order: z.number().int() })),
  domains: z.array(z.string()),
  cells: z.array(
    z.object({
      id: z.string(),
      layer: z.string(),
      domain: z.string(),
      size: z.number().int().nonnegative(),
    }),
  ),
  edges: z.array(z.object({ from: z.string(), to: z.string(), weight: z.number().int() })),
  warnings: z.array(z.string()).default([]),
});

export const cellSymbolsInputSchema = z.object({
  cells: z.array(z.string()).min(1),
  limit: z.number().int().positive().max(2000).default(200),
  offset: z.number().int().nonnegative().default(0),
});
export const cellSymbolsOutputSchema = z.object({
  total: z.number().int().nonnegative(),
  symbols: z.array(z.object({ key: z.string(), name: z.string(), kind: entityKindSchema, file: z.string().optional() })),
});

export const getEntityInputSchema = z.object({ key: z.string().min(1) });
export const getEntityOutputSchema = z.object({
  entity: z.object({
    key: z.string(),
    kind: entityKindSchema,
    name: z.string(),
    file: z.string().optional(),
    tags: z.record(z.string(), tagValueSchema).optional(),
    note: z.string().optional(),
  }),
});

export const getRelationsInputSchema = z.object({
  key: z.string().min(1),
  direction: z.enum(['incoming', 'outgoing']).default('outgoing'),
  kind: z.string().optional(),
  depth: z.number().int().min(1).max(3).default(1),
});
export const getRelationsOutputSchema = z.object({
  relations: z.array(
    z.object({
      from: z.string(),
      to: z.string(),
      kind: z.string(),
      weight: z.number().int(),
      depth: z.number().int().positive(),
    }),
  ),
});

export const getImpactInputSchema = z.object({
  base: z.string().optional(),
  head: z.string().optional(),
});
export const getImpactOutputSchema = z.object({
  changedFiles: z.array(z.string()),
  changedCells: z.array(z.string()),
  impactedCells: z.array(z.object({ id: z.string(), distance: z.number().int() })),
  warnings: z.array(z.string()).default([]),
});

export const diffLineSchema = z.object({
  kind: z.enum(['context', 'add', 'remove']),
  oldLine: z.number().int().positive().optional(),
  newLine: z.number().int().positive().optional(),
  text: z.string(),
});
export type DiffLine = z.infer<typeof diffLineSchema>;

export const diffHunkSchema = z.object({
  header: z.string().min(1),
  lines: z.array(diffLineSchema),
});
export type DiffHunk = z.infer<typeof diffHunkSchema>;

/** A change brief file plus its unified-diff hunks. */
export const fileDiffSchema = fileChangeSchema.extend({
  hunks: z.array(diffHunkSchema).default([]),
});
export type FileDiff = z.infer<typeof fileDiffSchema>;

export const getDiffInputSchema = z.object({
  base: z.string().min(1).optional(),
  head: z.string().min(1).optional(),
  /** Restrict the diff to one path. */
  path: z.string().min(1).optional(),
});
export const getDiffOutputSchema = z.object({
  base: z.string().min(1),
  head: z.string().nullable().default(null),
  files: z.array(fileDiffSchema),
  truncated: z.boolean().default(false),
});

export const listTagsInputSchema = z.object({
  status: tagStatusSchema.optional(),
  /** Filter on the computed orphan flag, not on the durable status. */
  orphaned: z.boolean().optional(),
  limit: z.number().int().positive().max(2000).default(200),
  offset: z.number().int().nonnegative().default(0),
});
export const tagSummarySchema = z.object({
  tag: tagAssignmentSchema,
  /** Derived from the current graph: target.key does not resolve. Never stored. */
  orphaned: z.boolean().default(false),
});
export type TagSummary = z.infer<typeof tagSummarySchema>;
export const listTagsOutputSchema = z.object({
  total: z.number().int().nonnegative(),
  tags: z.array(tagSummarySchema),
});

export const proposeTagInputSchema = z.object({
  target: z.object({
    key: z.string().min(1),
    kind: entityKindSchema,
    name: z.string().min(1),
    file: z.string().optional(),
  }),
  tags: z.record(z.string(), tagValueSchema),
  note: z.string().optional(),
  evidence: z.string().optional(),
  confidence: z.number().min(0).max(1).optional(),
});
export const proposeTagOutputSchema = z.object({
  proposal: tagAssignmentSchema,
  accepted: z.boolean(),
});

export const listTasksInputSchema = z.object({
  statuses: z.array(taskStatusSchema).optional(),
  source: taskSourceSchema.optional(),
  labels: z.array(z.string()).optional(),
  parent: z.string().optional(),
  search: z.string().optional(),
  limit: z.number().int().positive().max(1000).default(200),
  offset: z.number().int().nonnegative().default(0),
});
export const listTasksOutputSchema = z.object({
  tasks: z.array(taskSchema),
  total: z.number().int().nonnegative(),
});

export const getTaskInputSchema = z.object({ key: z.string().min(1) });
export const getTaskOutputSchema = z.object({ task: taskSchema });

export const taskBriefInputSchema = z.object({
  key: z.string().min(1),
  context: taskContextSchema.default({ filesToRead: [], commands: [], rules: [] }),
});
export const taskBriefOutputSchema = z.object({ brief: taskBriefSchema });

/** The tool registry: one source for MCP JSON Schema, validation and docs. */
export const mcpTools = {
  getMatrix: { name: 'get_matrix', input: getMatrixInputSchema, output: getMatrixOutputSchema },
  cellSymbols: { name: 'cell_symbols', input: cellSymbolsInputSchema, output: cellSymbolsOutputSchema },
  getEntity: { name: 'get_entity', input: getEntityInputSchema, output: getEntityOutputSchema },
  getRelations: { name: 'get_relations', input: getRelationsInputSchema, output: getRelationsOutputSchema },
  getImpact: { name: 'get_impact', input: getImpactInputSchema, output: getImpactOutputSchema },
  getDiff: { name: 'get_diff', input: getDiffInputSchema, output: getDiffOutputSchema },
  listTags: { name: 'list_tags', input: listTagsInputSchema, output: listTagsOutputSchema },
  proposeTag: { name: 'propose_tag', input: proposeTagInputSchema, output: proposeTagOutputSchema },
  listTasks: { name: 'list_tasks', input: listTasksInputSchema, output: listTasksOutputSchema },
  getTask: { name: 'get_task', input: getTaskInputSchema, output: getTaskOutputSchema },
  taskBrief: { name: 'task_brief', input: taskBriefInputSchema, output: taskBriefOutputSchema },
} as const;
