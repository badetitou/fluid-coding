import type { ReactNode } from 'react';
import { cn } from '@/lib/utils';

interface TaskSectionTitleProps {
  children: ReactNode;
  className?: string;
}

/** The violet sub-heading of a section in the task panel. */
export function TaskSectionTitle({ children, className }: TaskSectionTitleProps) {
  return <h3 className={cn('mt-3.5 mb-1.5 text-sm font-semibold text-info', className)}>{children}</h3>;
}
