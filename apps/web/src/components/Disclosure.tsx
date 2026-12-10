import { useState, type ReactNode } from 'react';
import { ChevronRight } from 'lucide-react';
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from '@/components/ui/collapsible';
import { cn } from '@/lib/utils';

interface DisclosureProps {
  children: ReactNode;
  /** Summary text; defaults to "Details". */
  label?: string;
  /** Short hint after the label, hidden on narrow screens. */
  note?: string;
  className?: string;
}

/** The one collapsed-by-default "Details" section: a Radix collapsible, so Enter and Space toggle it. */
export function Disclosure({ children, label = 'Details', note, className }: DisclosureProps) {
  const [open, setOpen] = useState(false);
  return (
    <Collapsible
      open={open}
      onOpenChange={setOpen}
      className={cn('min-w-0 rounded-lg border border-border bg-background', className)}
    >
      <CollapsibleTrigger className="group flex w-full cursor-pointer items-center justify-between gap-2.5 rounded-lg px-3.5 py-2.5 text-left font-semibold outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50">
        <span>{label}</span>
        {note ? (
          <span className="min-w-0 text-right text-sm font-normal text-muted-foreground max-sm:hidden">{note}</span>
        ) : null}
        <ChevronRight
          aria-hidden="true"
          className="size-4 shrink-0 text-muted-foreground transition-transform duration-150 group-data-[state=open]:rotate-90 motion-reduce:transition-none"
        />
      </CollapsibleTrigger>
      <CollapsibleContent className="flex min-w-0 flex-col gap-4 px-3.5 pt-1 pb-3.5">
        {children}
      </CollapsibleContent>
    </Collapsible>
  );
}
