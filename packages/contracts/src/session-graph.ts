import { z } from 'zod';

import { costSchema } from './cost';

// Mirrors fluid_core::session_graph. Rust structs own the wire shape; zod validates the analysis
// response and shared fixture. Fields are camelCase and Option<T> is always present as null.

export const tokenUsageSchema = z.object({
  input: z.number().int().nonnegative(),
  output: z.number().int().nonnegative(),
  cacheRead: z.number().int().nonnegative(),
  // ADR-0085. A trace stored before they existed omits them.
  cacheWrite: z.number().int().nonnegative().default(0),
  reasoningOutput: z.number().int().nonnegative().default(0),
});
export type TokenUsage = z.infer<typeof tokenUsageSchema>;

export const spanAttributeSchema = z.object({
  key: z.string(),
  value: z.string(),
});
export type SpanAttribute = z.infer<typeof spanAttributeSchema>;

export const traceSpanSchema = z.object({
  spanId: z.string(),
  parentSpanId: z.string().nullable(),
  traceId: z.string(),
  conversationId: z.string().nullable(),
  sessionId: z.string().nullable(),
  operation: z.string(),
  name: z.string(),
  agentName: z.string().nullable(),
  providerName: z.string().nullable(),
  startMs: z.number().int(),
  endMs: z.number().int(),
  durationMs: z.number().int().nonnegative(),
  tokens: tokenUsageSchema.nullable(),
  errorType: z.string().nullable(),
  toolName: z.string().nullable(),
  toolCallId: z.string().nullable(),
  contentRef: z.string().nullable(),
  attributes: z.array(spanAttributeSchema),
  // gen_ai.* fields (ADR-0085). A trace stored before they existed omits them.
  agentId: z.string().nullable().default(null),
  agentVersion: z.string().nullable().default(null),
  agentDescription: z.string().nullable().default(null),
  requestModel: z.string().nullable().default(null),
  responseModel: z.string().nullable().default(null),
  finishReasons: z.array(z.string()).default([]),
  toolType: z.string().nullable().default(null),
  skillName: z.string().nullable().default(null),
  skillSourceUri: z.string().nullable().default(null),
  // fluid.cost.usd: derived when the trace is served, never stored; absent means unpriced.
  cost: costSchema.nullable().default(null),
});
export type TraceSpan = z.infer<typeof traceSpanSchema>;

export const traceSessionSchema = z.object({
  id: z.string(),
  title: z.string(),
  agent: z.string(),
  provider: z.string(),
  conversationId: z.string().nullable(),
  startMs: z.number().int(),
  endMs: z.number().int(),
});
export type TraceSession = z.infer<typeof traceSessionSchema>;

export const sessionTraceSchema = z.object({
  sessions: z.array(traceSessionSchema),
  spans: z.array(traceSpanSchema),
});
export type SessionTrace = z.infer<typeof sessionTraceSchema>;

/** Which way the tree grows: children below their parent, or to its right. */
export const layoutDirectionSchema = z.enum(['down', 'right']);
export type LayoutDirection = z.infer<typeof layoutDirectionSchema>;

export const graphOptionsSchema = z.object({
  maxNodes: z.number().int().nonnegative().default(300),
  maxCallsPerBatch: z.number().int().nonnegative().default(8),
  expanded: z.array(z.string()).default([]),
  direction: layoutDirectionSchema.default('down'),
});
export type GraphOptions = z.infer<typeof graphOptionsSchema>;

export const graphNodeSchema = z.object({
  id: z.string(),
  kind: z.string(),
  label: z.string(),
  sessionId: z.string(),
  spanId: z.string().nullable(),
  parentId: z.string().nullable(),
  depth: z.number().int().nonnegative(),
  lane: z.number().int().nonnegative(),
  x: z.number(),
  y: z.number(),
  width: z.number().nonnegative(),
  height: z.number().nonnegative(),
  durationMs: z.number().int().nonnegative(),
  startMs: z.number().int(),
  tokens: tokenUsageSchema.nullable(),
  expandable: z.boolean(),
  expanded: z.boolean(),
  children: z.array(z.string()),
  contentRef: z.string().nullable(),
  errorType: z.string().nullable(),
});
export type GraphNode = z.infer<typeof graphNodeSchema>;

export const graphEdgeSchema = z.object({
  id: z.string(),
  source: z.string(),
  target: z.string(),
  callCount: z.number().int().nonnegative(),
  totalDurationMs: z.number().int().nonnegative(),
  avgDurationMs: z.number().int().nonnegative(),
  errorCount: z.number().int().nonnegative(),
  intensity: z.number().min(0).max(1),
  label: z.string(),
  toolNames: z.array(z.string()),
});
export type GraphEdge = z.infer<typeof graphEdgeSchema>;

export const graphStatsSchema = z.object({
  nodeCount: z.number().int().nonnegative(),
  edgeCount: z.number().int().nonnegative(),
  toolCallCount: z.number().int().nonnegative(),
  totalDurationMs: z.number().int().nonnegative(),
  droppedNodes: z.number().int().nonnegative(),
});
export type GraphStats = z.infer<typeof graphStatsSchema>;

export const sessionGraphSchema = z.object({
  sessions: z.array(traceSessionSchema),
  nodes: z.array(graphNodeSchema),
  edges: z.array(graphEdgeSchema),
  stats: graphStatsSchema,
  direction: layoutDirectionSchema.default('down'),
});
export type SessionGraph = z.infer<typeof sessionGraphSchema>;
