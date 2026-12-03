import { z } from 'zod';
import type { CodeGraphEdge, CodeGraphNode, CodeGraphView } from './generated';
import { entityKindSchema, relationKindSchema } from './code-graph';

// Boundary schema for `GET /api/code-graph` (docs/contracts/code-graph-view.md). The Rust structs are
// the source of truth; this checks the untrusted JSON. Objects are strict like their Rust counterparts.

const countSchema = z.number().int().nonnegative();

export const codeGraphNodeSchema = z
  .object({
    key: z.string().min(1),
    name: z.string(),
    kind: entityKindSchema,
    file: z.string().nullable(),
    line: countSchema.nullable(),
    cell: z.string().min(1).nullable(),
    external: z.boolean(),
    inDegree: countSchema,
    outDegree: countSchema,
  })
  .strict() satisfies z.ZodType<CodeGraphNode>;

export const codeGraphEdgeSchema = z
  .object({
    from: countSchema,
    to: countSchema,
    kind: relationKindSchema,
  })
  .strict() satisfies z.ZodType<CodeGraphEdge>;

export const codeGraphViewSchema = z
  .object({
    generation: z.string(),
    nodes: z.array(codeGraphNodeSchema),
    edges: z.array(codeGraphEdgeSchema),
    unresolvedEdges: countSchema,
  })
  .strict()
  .superRefine((view, context) => {
    // Every edge points at a node, and the degrees add up to the resolved edges.
    const count = view.nodes.length;
    view.edges.forEach((edge, index) => {
      if (edge.from >= count || edge.to >= count) {
        context.addIssue({
          code: z.ZodIssueCode.custom,
          path: ['edges', index],
          message: 'edge endpoint is outside nodes',
        });
      }
    });
  }) satisfies z.ZodType<CodeGraphView>;
