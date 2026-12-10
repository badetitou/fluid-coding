import type { ReactNode } from 'react';

interface PageHeaderProps {
  title: string;
  actions?: ReactNode;
}

export function PageHeader({ title, actions }: PageHeaderProps) {
  return (
    <header className="flex flex-wrap items-end justify-between gap-5 border-b border-border pb-4">
      <h1 className="min-w-0 text-[length:var(--fs-h1)] tracking-tight [overflow-wrap:anywhere] sm:min-w-[260px]">
        {title}
      </h1>
      {actions ? <div className="flex flex-wrap items-center gap-2">{actions}</div> : null}
    </header>
  );
}
