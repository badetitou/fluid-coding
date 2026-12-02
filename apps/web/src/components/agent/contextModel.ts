import type { ContextUsage } from '@fluid-coding/contracts';

/** How full the agent's context is, ready to draw. `ratio` runs from 0 to 1. */
export interface ContextFill {
  ratio: number;
  percent: number;
  label: string;
}

/** Thousands and millions as a short count: 950, 12k, 1.2M. */
export function formatTokens(count: number): string {
  if (count >= 1_000_000) return `${(count / 1_000_000).toFixed(1).replace(/\.0$/, '')}M`;
  if (count >= 1_000) return `${Math.round(count / 1_000)}k`;
  return `${count}`;
}

/** The fill of the context the agent reported; `null` when there is nothing to show yet. */
export function contextFill(usage: ContextUsage | null | undefined): ContextFill | null {
  if (!usage || usage.size <= 0) return null;
  const ratio = Math.min(1, usage.used / usage.size);
  const percent = Math.round(ratio * 100);
  return {
    ratio,
    percent,
    label: `${formatTokens(usage.used)} of ${formatTokens(usage.size)} tokens in context (${percent}%)`,
  };
}
