import { useState } from 'react';
import type { ApiMode } from '../api/client';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { cn } from '@/lib/utils';
import type { WorkspaceData } from '../data/workspace';
import { AmbientRail } from './AmbientRail';
import { PairButton } from './PairButton';
import { statusBar, statusGroup } from './shellStyles';
import { ModelProgress } from './ModelProgress';
import { StatusPanel } from './StatusPanel';
import { dotClass, serviceLabel, warningLabel } from './statusModel';

interface StatusBarViewProps {
  workspace: WorkspaceData;
  mode: ApiMode;
  /** The Model is processing a version: show the progress ring. */
  processing?: boolean;
}

const dotTone: Record<string, string> = {
  'is-online': 'text-success',
  'is-offline': 'text-warning',
};

const item =
  'inline-flex items-center gap-1.5 rounded-sm outline-none hover:text-primary focus-visible:ring-[3px] focus-visible:ring-ring/50';

/** Presentational status bar: every item either navigates or expands the facts reported by the server. */
export function StatusBarView({ workspace, mode, processing = false }: StatusBarViewProps) {
  const [open, setOpen] = useState(false);
  const { health, warnings } = workspace;
  return (
    <footer className={statusBar} aria-label="Workspace status">
      <div className={statusGroup}>
        <Popover open={open} onOpenChange={setOpen}>
          <PopoverTrigger className={item} title="Show the workspace status">
            <span
              className={cn('inline-block size-[7px] rounded-full bg-current text-muted-foreground', dotTone[dotClass(health)])}
              aria-hidden="true"
            />
            {serviceLabel(health, mode)}
          </PopoverTrigger>
          <PopoverContent
            align="start"
            side="top"
            className="max-h-[min(70vh,520px)] w-[min(420px,calc(100vw-2rem))] overflow-auto p-3.5"
          >
            <StatusPanel workspace={workspace} mode={mode} onNavigate={() => setOpen(false)} />
          </PopoverContent>
        </Popover>
        {warnings.length > 0 ? (
          <button
            type="button"
            className={cn(item, 'text-warning')}
            onClick={() => setOpen(true)}
            title="Show the index warnings"
          >
            {warningLabel(warnings.length)}
          </button>
        ) : null}
        {processing ? <ModelProgress /> : null}
      </div>
      <AmbientRail />
      <PairButton mode={mode} />
    </footer>
  );
}
