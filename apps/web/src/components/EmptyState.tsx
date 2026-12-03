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
    <div className="empty-state" role={role}>
      <span className="empty-mark" aria-hidden="true" />
      <strong>{title}</strong>
      {detail ? <p>{detail}</p> : null}
      {action ? <div className="empty-action">{action}</div> : null}
    </div>
  );
}
