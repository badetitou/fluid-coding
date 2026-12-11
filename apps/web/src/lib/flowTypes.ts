import type { TokenUsage } from '@fluid-coding/contracts';
import type { Edge, Node } from '@xyflow/react';

export type TraceKind =
  | 'session'
  | 'task'
  | 'turn'
  | 'toolBatch'
  | 'tool'
  | 'subagent'
  | 'mcpServer'
  | 'exception'
  | 'message';

export interface TraceCrumb {
  id: string;
  label: string;
}

export interface TraceNodeData extends Record<string, unknown> {
  kind: TraceKind;
  label: string;
  sessionId: string;
  spanId: string | null;
  parentId: string | null;
  depth: number;
  durationMs: number;
  tokens: TokenUsage | null;
  expandable: boolean;
  expanded: boolean;
  childCount: number;
  contentRef: string | null;
  errorType: string | null;
  excerpt: string;
  breadcrumb: TraceCrumb[];
  /** Live view only: transient entrance animation. */
  fresh?: 'pop' | 'ring' | null;
}

export interface TraceEdgeData extends Record<string, unknown> {
  callCount: number;
  totalDurationMs: number;
  avgDurationMs: number;
  errorCount: number;
  intensity: number;
  label: string;
  toolNames: string[];
  expandSpanId: string | null;
}

export type TraceFlowNode = Node<TraceNodeData, 'trace' | 'subagent'>;
export type TraceFlowEdge = Edge<TraceEdgeData, 'toolBatch' | 'smoothstep'>;
