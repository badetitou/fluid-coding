import { cn } from '@/lib/utils';
import { formatSpan, formatTokens, type TimelineBar as Bar, type TimelineMode } from './model';

interface TimelineBarProps {
  bar: Bar;
  mode: TimelineMode;
  zoomed: boolean;
  onZoom(id: string): void;
}

/** One span: a button, so Tab reaches it and Enter or Space zooms to it. */
export function TimelineBar({ bar, mode, zoomed, onZoom }: TimelineBarProps) {
  const agent = bar.kind === 'agent';
  const value = mode === 'tokens' ? `${formatTokens(bar.tokens)} tok` : formatSpan(bar.durationMs);
  const summary = `${bar.label}, ${formatSpan(bar.durationMs)}, ${formatTokens(bar.tokens)} tokens${bar.error ? ', failed' : ''}`;
  return (
    <button
      type="button"
      title={summary}
      aria-label={summary}
      aria-pressed={zoomed}
      onClick={() => onZoom(bar.id)}
      className={cn(
        'absolute flex min-w-[3px] items-center gap-1.5 overflow-hidden rounded-[5px] border text-left text-xs outline-none',
        'transition-opacity focus-visible:z-10 focus-visible:ring-2 focus-visible:ring-ring',
        agent ? 'border-border px-2 text-foreground' : 'border-transparent',
        bar.error ? 'bg-destructive/40' : 'bg-primary/15',
        !bar.match && 'opacity-25',
      )}
      style={{
        left: `${bar.left}%`,
        width: `${bar.width}%`,
        top: bar.top,
        height: bar.height,
        ...(mode === 'tokens' && !bar.error
          ? { backgroundColor: `color-mix(in srgb, var(--primary) ${Math.round(8 + bar.weight * 55)}%, transparent)` }
          : null),
      }}
    >
      {agent ? (
        <>
          <span className="min-w-0 flex-1 truncate font-medium">{bar.label}</span>
          <span className="shrink-0 text-muted-foreground tabular-nums">{value}</span>
        </>
      ) : null}
    </button>
  );
}
