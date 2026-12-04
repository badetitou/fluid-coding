import type { CSSProperties } from 'react';
import { Metric } from '../../components/Metric';
import { capNote, type MetricItem } from './model';

interface MetricsViewProps {
  items: MetricItem[];
  total: number;
}

/** The `metrics` shape: one card per item. Cards ease in one after the other, the first twelve only. */
export function MetricsView({ items, total }: MetricsViewProps) {
  const note = capNote(items.length, total, 'metric');
  return (
    <div className="pr-metrics">
      <div className="metric-strip" role="group" aria-label="Metrics">
        {items.map((item, index) => (
          <div key={index} className="pr-metric" style={{ '--i': Math.min(index, 12) } as CSSProperties}>
            <Metric
              label={item.label}
              value={
                <>
                  {item.value}
                  {item.unit ? <span className="pr-unit"> {item.unit}</span> : null}
                </>
              }
            />
          </div>
        ))}
      </div>
      {note ? <p className="pr-note">{note}</p> : null}
    </div>
  );
}
