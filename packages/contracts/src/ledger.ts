import { z } from 'zod';
import { findingSchema } from './plugin-shapes';

// Mirrors GET/PUT /api/review/ledger and POST /api/review/ledger/view
// (crates/fluid-server/src/routes/ledger.rs, ADR-0066 Finding Ledger).
const count = z.number().int().nonnegative();

export const verdictSchema = z.enum(['useful', 'notUseful', 'notAProblem']);
export type Verdict = z.infer<typeof verdictSchema>;

export const probationSchema = z.enum(['active', 'probation']);

export const ruleFeedbackSchema = z.object({
  rule: z.string().min(1),
  useful: count,
  notUseful: count,
  notAProblem: count,
  total: count,
  notUsefulRate: z.number().min(0).max(1),
  probation: probationSchema,
  reason: z.string().nullable(),
});

export const feedbackEntrySchema = z.object({
  findingId: z.string().min(1),
  rule: z.string().min(1),
  repeatKey: z.string().min(1),
  verdict: verdictSchema,
  at: z.string(),
});

export const ledgerResponseSchema = z.object({
  version: z.literal(1),
  revision: count,
  recovered: z.boolean(),
  blindFirst: z.boolean(),
  rules: z.array(ruleFeedbackSchema),
  entries: z.array(feedbackEntrySchema),
});
export type LedgerResponse = z.infer<typeof ledgerResponseSchema>;

// The client never sends a time: the server stamps it.
export const ledgerOpSchema = z.discriminatedUnion('op', [
  z
    .object({
      op: z.literal('record'),
      findingId: z.string().min(1),
      rule: z.string().min(1),
      repeatKey: z.string().min(1),
      verdict: verdictSchema,
    })
    .strict(),
  z.object({ op: z.literal('clear'), findingId: z.string().min(1) }).strict(),
  z.object({ op: z.literal('clearRule'), rule: z.string().min(1) }).strict(),
  z.object({ op: z.literal('setBlindFirst'), on: z.boolean() }).strict(),
]);
export type LedgerOp = z.infer<typeof ledgerOpSchema>;

export const ledgerRequestSchema = z
  .object({ ifRevision: count.optional(), ops: z.array(ledgerOpSchema) })
  .strict();
export type LedgerRequest = z.infer<typeof ledgerRequestSchema>;

export const ledgerFindingsSchema = z
  .object({
    scope: z.string(),
    blindFirst: z.boolean(),
    findings: z.array(findingSchema),
    shown: count,
    total: count,
    rules: z.array(
      z.object({
        rule: z.string().min(1),
        shown: count,
        total: count,
        feedback: ruleFeedbackSchema,
        collapsedReason: z.string().nullable(),
        sample: z.array(findingSchema),
      }),
    ),
    withheld: z.array(z.object({ path: z.string().min(1), count })),
    dismissed: count,
    dismissedKeys: z.array(
      z.object({
        rule: z.string().min(1),
        repeatKey: z.string().min(1),
        count,
        findingIds: z.array(z.string().min(1)),
      }),
    ),
  })
  .superRefine((view, ctx) => {
    if (view.findings.length !== view.shown) {
      ctx.addIssue({ code: 'custom', message: 'shown must equal the listed findings' });
    }
    for (const rule of view.rules) {
      if (rule.shown > rule.total) {
        ctx.addIssue({ code: 'custom', message: `rule ${rule.rule}: shown exceeds total` });
      }
      if (rule.collapsedReason !== null && rule.shown !== 0) {
        ctx.addIssue({ code: 'custom', message: `rule ${rule.rule}: collapsed rules list nothing` });
      }
      if (rule.sample.length > 3 || (rule.collapsedReason === null && rule.sample.length > 0)) {
        ctx.addIssue({ code: 'custom', message: `rule ${rule.rule}: a sample is only for collapsed rules, at most 3` });
      }
    }
  });
export type LedgerFindings = z.infer<typeof ledgerFindingsSchema>;
