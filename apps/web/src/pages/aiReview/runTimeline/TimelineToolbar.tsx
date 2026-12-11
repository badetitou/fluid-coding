import { Search } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from '@/components/ui/tooltip';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import type { TimelineMode } from './model';

interface TimelineToolbarProps {
  mode: TimelineMode;
  onMode(mode: TimelineMode): void;
  query: string;
  onQuery(query: string): void;
  zoomed: boolean;
  onResetZoom(): void;
}

const ITEM = 'h-7 rounded-sm px-3 text-muted-foreground data-[state=on]:bg-primary/15 data-[state=on]:text-primary';

/** Time / Tokens / Cost, a search box and the way back from a zoom. Cost stays off: no price table exists. */
export function TimelineToolbar({ mode, onMode, query, onQuery, zoomed, onResetZoom }: TimelineToolbarProps) {
  return (
    <div className="flex min-w-0 flex-wrap items-center gap-2">
      <ToggleGroup
        type="single"
        value={mode}
        aria-label="Measure"
        size="sm"
        className="gap-0.5 rounded-md border bg-background p-0.5"
        onValueChange={(next) => {
          if (next === 'time' || next === 'tokens') onMode(next);
        }}
      >
        <ToggleGroupItem value="time" className={ITEM}>Time</ToggleGroupItem>
        <ToggleGroupItem value="tokens" className={ITEM}>Tokens</ToggleGroupItem>
        <TooltipProvider>
          <Tooltip>
            <TooltipTrigger asChild>
              <span tabIndex={0} className="inline-flex" aria-label="Cost, no pricing data yet">
                <ToggleGroupItem value="cost" disabled className={ITEM}>Cost</ToggleGroupItem>
              </span>
            </TooltipTrigger>
            <TooltipContent>no pricing data yet</TooltipContent>
          </Tooltip>
        </TooltipProvider>
      </ToggleGroup>
      <p className="m-0 hidden text-xs text-muted-foreground sm:block">Click a block to zoom in</p>
      {zoomed ? (
        <Button type="button" variant="ghost" size="sm" onClick={onResetZoom}>
          Show whole run
        </Button>
      ) : null}
      <div className="relative ml-auto w-full min-w-0 sm:w-56">
        <Search aria-hidden="true" className="pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-muted-foreground" />
        <Input
          type="search"
          value={query}
          aria-label="Search agents"
          placeholder="Search"
          className="pl-8"
          onChange={(event) => onQuery(event.target.value)}
        />
      </div>
    </div>
  );
}
