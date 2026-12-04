import { z } from 'zod';

// A Change Brief is generated deterministically from git and the forge. The facts stay inspectable.

export const fileChangeSchema = z.object({
  path: z.string().min(1),
  oldPath: z.string().optional(),
  status: z.enum(['added', 'modified', 'deleted', 'renamed']),
  additions: z.number().int().nonnegative(),
  deletions: z.number().int().nonnegative(),
  binary: z.boolean().default(false),
});
export type FileChange = z.infer<typeof fileChangeSchema>;

export const checkResultSchema = z.object({
  id: z.string().min(1),
  label: z.string().min(1),
  status: z.enum(['pass', 'warn', 'fail', 'skip']),
  message: z.string().optional(),
  evidence: z.array(z.string()).default([]),
});
export type CheckResult = z.infer<typeof checkResultSchema>;

export const riskFactorSchema = z.object({
  id: z.string().min(1),
  label: z.string().min(1),
  weight: z.number().min(0).max(1),
  detail: z.string().optional(),
});
export type RiskFactor = z.infer<typeof riskFactorSchema>;

export const changeBriefSchema = z.object({
  version: z.literal(1),
  id: z.string().min(1),
  base: z.string().min(1),
  head: z.string().nullable(),
  createdAt: z.string().min(1),
  files: z.array(fileChangeSchema),
  checks: z.array(checkResultSchema).default([]),
  risk: z.object({
    level: z.enum(['low', 'medium', 'high']),
    factors: z.array(riskFactorSchema).default([]),
  }),
  intent: z
    .object({
      source: z.enum(['agent', 'commit', 'user']),
      text: z.string(),
    })
    .optional(),
});
export type ChangeBrief = z.infer<typeof changeBriefSchema>;
