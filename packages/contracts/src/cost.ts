import { z } from 'zod';
import type {
  Cost as GeneratedCost,
  ModelPrice as GeneratedModelPrice,
  PriceTable as GeneratedPriceTable,
  TaskCost as GeneratedTaskCost,
  TokenRates as GeneratedTokenRates,
} from './generated';

// Mirrors `fluid_core::cost` (#376). Rust structs own the wire shape; generated TypeScript types are
// the drift alarm. These schemas validate what the server sends, not a price file (Rust reads that).

/** An estimate, not a bill: `amount` is in `currency`, rounded to six decimals by the server. */
export const costSchema = z.object({
  currency: z.string().min(1),
  amount: z.number().nonnegative(),
}) satisfies z.ZodType<GeneratedCost>;
export type Cost = z.infer<typeof costSchema>;

/** Published rates per one million tokens. Cache write is not recorded today. */
export const tokenRatesSchema = z.object({
  input: z.number().nonnegative(),
  output: z.number().nonnegative(),
  cacheRead: z.number().nonnegative(),
}) satisfies z.ZodType<GeneratedTokenRates>;
export type TokenRates = z.infer<typeof tokenRatesSchema>;

export const modelPriceSchema = z.object({
  name: z.string().min(1),
  rates: tokenRatesSchema,
}) satisfies z.ZodType<GeneratedModelPrice>;
export type ModelPrice = z.infer<typeof modelPriceSchema>;

export const priceTableSchema = z.object({
  currency: z.string().min(1),
  models: z.array(modelPriceSchema),
}) satisfies z.ZodType<GeneratedPriceTable>;
export type PriceTable = z.infer<typeof priceTableSchema>;

/** A task total and the turns behind it; unpriced turns are never folded into the amount. */
export const taskCostSchema = z.object({
  total: costSchema,
  pricedTurns: z.number().int().nonnegative(),
  unpricedTurns: z.number().int().nonnegative(),
}) satisfies z.ZodType<GeneratedTaskCost>;
export type TaskCost = z.infer<typeof taskCostSchema>;
