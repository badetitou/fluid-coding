import { useId, type ReactNode } from 'react';
import { Card, CardContent, CardHeader } from '@/components/ui/card';
import { cn } from '@/lib/utils';

interface PanelProps {
  title?: ReactNode;
  subtitle?: string;
  actions?: ReactNode;
  children: ReactNode;
  className?: string;
  flush?: boolean;
  as?: 'section' | 'div' | 'aside';
}

export function Panel({
  title,
  subtitle,
  actions,
  children,
  className,
  flush = false,
  as = 'section',
}: PanelProps) {
  const titleId = useId();
  const Tag = as;

  return (
    <Card asChild className={cn('min-w-0 gap-0 overflow-hidden rounded-md py-0 shadow-none', className)}>
      <Tag aria-labelledby={title ? titleId : undefined}>
        {title ? (
          <CardHeader className="flex items-start justify-between gap-3.5 border-b border-line-soft px-4 py-3.5">
            <div className="min-w-0">
              <h2 className="text-lg font-bold tracking-[-0.01em] [overflow-wrap:anywhere]" id={titleId}>
                {title}
              </h2>
              {subtitle ? <p className="mt-0.5 text-sm text-muted-foreground">{subtitle}</p> : null}
            </div>
            {actions ? <div className="ml-auto flex flex-wrap items-center gap-2">{actions}</div> : null}
          </CardHeader>
        ) : null}
        <CardContent
          className={cn('min-w-0 px-4 py-3.5', flush && 'p-0')}
        >
          {children}
        </CardContent>
      </Tag>
    </Card>
  );
}
