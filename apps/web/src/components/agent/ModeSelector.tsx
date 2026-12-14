import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import { cn } from '@/lib/utils';
import { DOCK_MODES, type DockMode } from './modeModel';

interface ModeSelectorProps {
  mode: DockMode;
  projectName: string;
  onChange(mode: DockMode): void;
}

/** auto · Ask · Create a task: the dock's one mode control. Arrow keys move between the choices. */
export function ModeSelector({ mode, onChange }: ModeSelectorProps) {
  return (
    <div className="min-w-0 px-3 pt-2 pb-1">
      <ToggleGroup type="single" value={mode} aria-label="Agent mode" size="sm"
        className="w-full gap-0.5 rounded-md border bg-background p-0.5"
        onValueChange={(next) => { if (next) onChange(next as DockMode); }}>
        {DOCK_MODES.map((item) => (
          <ToggleGroupItem key={item.id} value={item.id}
            className={cn('h-auto min-w-0 flex-auto rounded-sm px-2.5 py-1.5 whitespace-normal break-words text-muted-foreground data-[state=on]:bg-primary/15 data-[state=on]:text-primary',
              item.id === 'task' && 'grow-[2]')}>
            {item.label}
          </ToggleGroupItem>
        ))}
      </ToggleGroup>
    </div>
  );
}
