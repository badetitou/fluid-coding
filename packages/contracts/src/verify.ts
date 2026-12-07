import { z } from 'zod';
import { findingStateSchema, pluginFindingsSchema } from './plugin-shapes';

// Mirrors POST /api/review/verify (crates/fluid-server/src/routes/review_verify.rs, ADR-0066, #296).
const count = z.number().int().nonnegative();

// The request has no field for a command, a path or a budget: they come from the project config.
export const verifyRequestSchema = z
  .object({ answer: pluginFindingsSchema, findingIds: z.array(z.string().min(1)).max(2000).optional() })
  .strict();
export type VerifyRequest = z.infer<typeof verifyRequestSchema>;

export const verifyErrorCodeSchema = z.enum(['timeout', 'agent_unavailable', 'no_test_command', 'test_infra_error']);
export type VerifyErrorCode = z.infer<typeof verifyErrorCodeSchema>;

export const findingVerificationSchema = z.object({
  id: z.string().min(1),
  state: findingStateSchema,
  reason: z.string().min(1),
  attempted: z.boolean(),
  error: z.object({ code: verifyErrorCodeSchema, message: z.string().min(1) }).optional(),
});
export type FindingVerification = z.infer<typeof findingVerificationSchema>;

export const verifyResponseSchema = z
  .object({
    scope: z.string(),
    budget: z.object({
      maxFindings: count.min(1),
      findingTimeoutSecs: count.min(1),
      totalTimeoutSecs: count.min(1),
    }),
    attempted: count,
    results: z.array(findingVerificationSchema),
  })
  .superRefine((response, ctx) => {
    const issue = (message: string) => ctx.addIssue({ code: 'custom', message });
    if (response.attempted !== response.results.filter((r) => r.attempted).length) {
      issue('attempted must count the results that were attempted');
    }
    if (response.attempted > response.budget.maxFindings) issue('attempted exceeds the budget');
    for (const result of response.results) {
      if (result.error && !result.attempted) issue(`${result.id}: an error needs an attempt`);
    }
  });
export type VerifyResponse = z.infer<typeof verifyResponseSchema>;
