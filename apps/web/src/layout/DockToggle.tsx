import { PanelRight } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';

interface DockToggleProps {
  open: boolean;
  onToggle: () => void;
}

/** Icon-only top-bar control that shows or hides the AI chat side panel. */
export function DockToggle({ open, onToggle }: DockToggleProps) {
  const label = open ? 'Hide the AI chat panel' : 'Show the AI chat panel';
  return (
    <Button
      type="button"
      variant="outline"
      size="icon-xs"
      // The shell hands focus back to this marker when the panel closes from inside.
      data-dock-toggle=""
      data-open={open}
      className={cn('bg-card text-muted-foreground hover:text-primary max-[720px]:size-11', open && 'border-primary text-primary')}
      onClick={onToggle}
      aria-pressed={open}
      aria-controls="agent-dock"
      aria-label={label}
      title={label}
    >
      <PanelRight aria-hidden="true" className="size-4" />
    </Button>
  );
}
