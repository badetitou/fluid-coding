import { z } from 'zod';
import { fileChangeSchema } from './change-brief';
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
  'get_diff',
  'list_tasks',
  'get_task',
  'task_brief',
]);
export type McpToolName = z.infer<typeof mcpToolNameSchema>;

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
  getDiff: { name: 'get_diff', input: getDiffInputSchema, output: getDiffOutputSchema },
  listTasks: { name: 'list_tasks', input: listTasksInputSchema, output: listTasksOutputSchema },
  getTask: { name: 'get_task', input: getTaskInputSchema, output: getTaskOutputSchema },
  taskBrief: { name: 'task_brief', input: taskBriefInputSchema, output: taskBriefOutputSchema },
} as const;
