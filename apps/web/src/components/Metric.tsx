import type { ReactNode } from 'react';

export type MetricTone = 'neutral' | 'good' | 'warn' | 'danger';

interface MetricProps {
  label: string;
  value: ReactNode;
  detail?: ReactNode;
  tone?: MetricTone;
}

export function Metric({ label, value, detail, tone = 'neutral' }: MetricProps) {
  return (
    <div className="metric" data-tone={tone}>
      <span className="metric-label">{label}</span>
      <strong className="metric-value">{value}</strong>
      {detail ? <span className="metric-detail">{detail}</span> : null}
    </div>
  );
}
