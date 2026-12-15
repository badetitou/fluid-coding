import { z } from 'zod';

// Mirrors fluid_core::session_graph::cat_timeline (docs/contracts/cat-timeline.md). The dataset is
// coding-agent-timeline's data v2, whose own reader (#417) validates every row. This schema only
// checks the version and the kind of each required root key, and lets the rest pass through, so a
// newer CAT field never breaks the fetch. Hand-written, not generated: the dataset is positional
// tuples and flat integer lists that ts-rs cannot describe without weighing fluid-core down (ADR-0034).

const list = z.array(z.unknown());

export const catDatasetSchema = z.looseObject({
  v: z.literal(2),
  t0: z.number().int(),
  built: z.string().optional(),
  kinds: list,
  projects: z.array(z.string()),
  sessions: list,
  prompts: list,
  tools: z.array(z.string()),
  details: z.array(z.string()),
  calls: z.array(z.number()),
  agents: list,
  callAgents: z.array(z.number()),
  requests: list,
  agentRequests: list,
  failClasses: list,
  fails: z.array(z.number()),
  failPats: list,
  failMsgs: list,
  compactions: list,
  apiErrors: list,
  repos: list,
  repoProjects: list,
  commitUrls: z.record(z.string(), z.unknown()),
  commits: list,
  prs: list,
  releases: list,
  plugins: z.record(z.string(), z.unknown()),
});
export type CatDataset = z.infer<typeof catDatasetSchema>;

/** The stable codes `GET /api/session-analysis/timeline` answers with when it has nothing to draw. */
export const catTimelineErrorCodeSchema = z.enum(['no_spans', 'no_timing', 'out_of_range']);
export type CatTimelineErrorCode = z.infer<typeof catTimelineErrorCodeSchema>;
