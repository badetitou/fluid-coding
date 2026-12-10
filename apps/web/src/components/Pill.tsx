import type { ReactNode } from 'react';
import { cva } from 'class-variance-authority';
import { cn } from '@/lib/utils';

export type PillTone =
  | 'neutral'
  | 'accent'
  | 'good'
  | 'warn'
  | 'danger'
  | 'violet'
  | 'muted';

const pillVariants = cva(
  'inline-flex items-center gap-1.5 whitespace-nowrap rounded-full border px-[9px] py-[3px] text-sm font-semibold',
  {
    variants: {
      tone: {
        neutral: 'border-border bg-muted text-muted-foreground',
        accent: 'border-primary/45 bg-primary/10 text-primary',
        good: 'border-success/45 bg-success/15 text-success',
        warn: 'border-warning/45 bg-warning/15 text-warning',
        danger: 'border-destructive/45 bg-destructive/15 text-destructive',
        violet: 'border-info/45 bg-info/15 text-info',
        muted: 'border-line-soft bg-muted text-muted-foreground',
      },
      dot: { true: "before:size-1.5 before:rounded-full before:bg-current before:content-['']", false: '' },
    },
  },
);

interface PillProps {
  tone?: PillTone;
  children: ReactNode;
  dot?: boolean;
  /** Kept for callers: every pill uses the UI font, so it has no effect. */
  mono?: boolean;
  title?: string;
}

export function Pill({ tone = 'neutral', children, dot = false, title }: PillProps) {
  return (
    <span className={cn(pillVariants({ tone, dot }))} title={title}>
      {children}
    </span>
  );
}
