import type { ReactNode } from 'react';

interface EmptyStateProps {
  title: string;
  detail?: string;
  action?: ReactNode;
  /** `status` for a pending load, `alert` for a failure: screen readers announce either. */
  role?: 'status' | 'alert';
}

export function EmptyState({ title, detail, action, role }: EmptyStateProps) {
  return (
    <div
      className="grid place-items-center gap-2.5 px-5 py-12 text-center text-muted-foreground max-sm:py-8"
      role={role}
    >
      <span aria-hidden="true" className="size-[34px] rounded-md border border-dashed border-border" />
      <strong className="text-foreground [overflow-wrap:anywhere]">{title}</strong>
      {detail ? <p className="max-w-prose [overflow-wrap:anywhere]">{detail}</p> : null}
      {action ? <div className="mt-2">{action}</div> : null}
    </div>
  );
}
