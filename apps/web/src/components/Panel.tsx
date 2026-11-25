import { useId, type ReactNode } from 'react';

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
  const classes = ['panel', flush ? 'is-flush' : '', className ?? ''].filter(Boolean).join(' ');

  return (
    <Tag className={classes} aria-labelledby={title ? titleId : undefined}>
      {title ? (
        <header className="panel-head">
          <div className="panel-heading">
            <h2 className="panel-title" id={titleId}>
              {title}
            </h2>
            {subtitle ? <p className="panel-subtitle">{subtitle}</p> : null}
          </div>
          {actions ? <div className="panel-actions">{actions}</div> : null}
        </header>
      ) : null}
      <div className="panel-body">{children}</div>
    </Tag>
  );
}
