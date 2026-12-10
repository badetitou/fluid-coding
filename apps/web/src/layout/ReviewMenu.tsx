import { useEffect, useState, type MutableRefObject, type ReactNode } from 'react';
import { ChevronDown } from 'lucide-react';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { cn } from '@/lib/utils';
import { MenuLabel } from './menuParts';
import type { MenuTrigger } from './reviewScope';

interface ReviewMenuProps {
  trigger: MenuTrigger;
  /** Filled with a function that closes the menu, so an async action can close it once it has succeeded. */
  closeRef: MutableRefObject<(() => void) | null>;
  children: ReactNode;
}

/** The "Review a branch" popover. Its trigger names the reviewed branch while one is set. */
export function ReviewMenu({ trigger, closeRef, children }: ReviewMenuProps) {
  const [open, setOpen] = useState(false);
  useEffect(() => {
    closeRef.current = () => setOpen(false);
    return () => {
      closeRef.current = null;
    };
  }, [closeRef]);
  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger
        data-reviewing={trigger.reviewing}
        aria-label={trigger.reviewing ? `${trigger.label}. Open the menu to review another branch` : trigger.label}
        className={cn(
          'group inline-flex h-6 max-w-[min(280px,100%)] min-w-0 items-center gap-1.5 rounded-full border bg-card px-2.5 font-mono text-sm outline-none hover:border-muted-foreground focus-visible:ring-[3px] focus-visible:ring-ring/50',
          trigger.reviewing && 'border-info text-info hover:border-info',
        )}
      >
        <span className="truncate">{trigger.label}</span>
        <ChevronDown
          aria-hidden="true"
          className="size-3.5 shrink-0 transition-transform duration-150 group-data-[state=open]:rotate-180 motion-reduce:transition-none"
        />
      </PopoverTrigger>
      <PopoverContent align="start" className="w-[min(420px,calc(100vw-2.25rem))] p-2">
        <MenuLabel>Review a branch</MenuLabel>
        {children}
      </PopoverContent>
    </Popover>
  );
}
