import type { ReactNode } from 'react';

export type PillTone =
  | 'neutral'
  | 'accent'
  | 'good'
  | 'warn'
  | 'danger'
  | 'violet'
  | 'muted';

interface PillProps {
  tone?: PillTone;
  children: ReactNode;
  dot?: boolean;
  mono?: boolean;
  title?: string;
}

export function Pill({ tone = 'neutral', children, dot = false, mono = true, title }: PillProps) {
  const classes = [
    'pill',
    `pill-${tone}`,
    dot ? 'has-dot' : '',
    mono ? 'is-mono' : 'is-sans',
  ]
    .filter(Boolean)
    .join(' ');
  return (
    <span className={classes} title={title}>
      {children}
    </span>
  );
}
