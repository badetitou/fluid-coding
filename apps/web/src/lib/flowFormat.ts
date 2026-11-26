export function formatDuration(ms: number): string {
  if (ms < 1000) return `${Math.round(ms)} ms`;
  if (ms < 60_000) return `${(ms / 1000).toFixed(1)} s`;
  return `${Math.floor(ms / 60_000)}m ${Math.round((ms % 60_000) / 1000)}s`;
}

export function clipExcerpt(text: string, max = 112): string {
  return text.length <= max ? text : `${text.slice(0, max - 1)}…`;
}

/** CSS variables only: the theme owns the palette, the call intensity owns the mix. */
export function edgePaint(intensity: number, errorCount: number): {
  stroke: string;
  strokeWidth: number;
} {
  const level = Number.isFinite(intensity) ? Math.min(1, Math.max(0, intensity)) : 0;
  const percent = Math.round(18 + level * 82);
  return {
    stroke:
      errorCount > 0 ? 'var(--red)' : `color-mix(in srgb, var(--teal) ${percent}%, var(--line))`,
    strokeWidth: Number((1 + level * 3).toFixed(2)),
  };
}
