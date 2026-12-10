import type { CSSProperties } from 'react';
import { Metric } from '../../components/Metric';
import { cn } from '@/lib/utils';
import { capNote, type MetricItem } from './model';
import { NOTE } from './styles';

interface MetricsViewProps {
  items: MetricItem[];
  total: number;
  /** Smaller cards, for the inspector window. */
  compact?: boolean;
}

/** The `metrics` shape: one card per item. Cards ease in one after the other, the first twelve only. */
export function MetricsView({ items, total, compact = false }: MetricsViewProps) {
  const note = capNote(items.length, total, 'metric');
  return (
    <div className="flex min-w-0 flex-col gap-2">
      <div
        className={cn(
          'grid gap-3',
          compact
            ? 'grid-cols-[repeat(auto-fill,minmax(min(110px,100%),1fr))]'
            : 'grid-cols-[repeat(auto-fill,minmax(min(190px,100%),1fr))]',
        )}
        role="group"
        aria-label="Metrics"
      >
        {items.map((item, index) => (
          <div
            key={index}
            className="flex min-w-0 motion-safe:animate-pr-in motion-safe:[animation-delay:calc(var(--i)*30ms)]"
            style={{ '--i': Math.min(index, 12) } as CSSProperties}
          >
            <Metric
              className="min-w-0 flex-auto [overflow-wrap:anywhere]"
              valueClassName={cn('[overflow-wrap:anywhere]', compact ? 'text-lg' : 'text-xl')}
              label={item.label}
              value={
                <>
                  {item.value}
                  {item.unit ? <span className="text-base font-semibold text-muted-foreground"> {item.unit}</span> : null}
                </>
              }
            />
          </div>
        ))}
      </div>
      {note ? <p className={NOTE}>{note}</p> : null}
    </div>
  );
}
