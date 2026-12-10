import type { ReactNode } from 'react';
import { cn } from '@/lib/utils';

/** Small caption above a group of rows in a top-bar menu. */
export function MenuLabel({ children }: { children: ReactNode }) {
  return <p className="m-0 px-2 pt-1 pb-1.5 text-sm text-muted-foreground">{children}</p>;
}

interface MenuItemButtonProps {
  title: string;
  detail: string;
  active?: boolean;
  disabled?: boolean;
  status?: string | null;
  /** Extra trailing content, such as an ahead counter. */
  trailing?: ReactNode;
  onClick: () => void;
}

/** A row of a top-bar menu: bold name over a muted detail, with the current/opening state on the right. */
export function MenuItemButton({
  title, detail, active = false, disabled, status, trailing, onClick,
}: MenuItemButtonProps) {
  return (
    <button
      type="button"
      role="listitem"
      data-active={active}
      disabled={disabled}
      onClick={onClick}
      className={cn(
        'flex min-h-11 w-full min-w-0 items-center justify-between gap-3.5 rounded-md px-2.5 py-2 text-left outline-none enabled:hover:bg-accent focus-visible:ring-[3px] focus-visible:ring-ring/50 sm:min-h-0',
        active && 'bg-primary/10 disabled:opacity-100',
        !active && 'disabled:cursor-progress',
      )}
    >
      <span className="grid min-w-0">
        <b className="truncate">{title}</b>
        <small className="truncate text-sm text-muted-foreground">{detail}</small>
      </span>
      {trailing}
      {status ? <span className="shrink-0 text-sm text-muted-foreground">{status}</span> : null}
    </button>
  );
}
