import type { ReactNode } from 'react';
import { Card } from '@/components/ui/card';
import { cn } from '@/lib/utils';

type MetricTone = 'neutral' | 'good' | 'warn' | 'danger';

interface MetricProps {
  label: string;
  value: ReactNode;
  detail?: ReactNode;
  tone?: MetricTone;
  className?: string;
  /** Extra classes of the figure, for a different size. */
  valueClassName?: string;
}

/** The accent bar on the left says the tone; the colour comes from the theme. */
const accent: Record<MetricTone, string> = {
  neutral: 'border-l-primary',
  good: 'border-l-success',
  warn: 'border-l-warning',
  danger: 'border-l-destructive',
};

export function Metric({ label, value, detail, tone = 'neutral', className, valueClassName }: MetricProps) {
  return (
    <Card
      data-tone={tone}
      className={cn('gap-[3px] rounded-md border-l-[3px] px-4 py-3.5 shadow-none', accent[tone], className)}
    >
      <span className="text-sm text-muted-foreground">{label}</span>
      <strong className={cn('text-(length:--fs-h1) leading-[1.2] font-bold tabular-nums', valueClassName)}>
        {value}
      </strong>
      {detail ? <span className="text-sm text-(--ink-2)">{detail}</span> : null}
    </Card>
  );
}
