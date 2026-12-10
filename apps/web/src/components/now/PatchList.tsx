import type { Now } from '@fluid-coding/contracts';
import { Loader2 } from 'lucide-react';
import { Button } from '../ui/button';
import { taskNumber } from '../../layout/reviewScope';
import { groupByTask } from '../../pages/now/reviewGroups';

type Patches = Now['toReview']['patches'];
type PendingPatch = Patches['items'][number];

interface PatchListProps {
  patches: Patches;
  applyingId: string | null;
  onApply: (patchId: string) => void;
}

function plural(count: number, singular: string): string {
  return `${count} ${count === 1 ? singular : `${singular}s`}`;
}

function PatchRow({ patch, applyingId, onApply }: Omit<PatchListProps, 'patches'> & { patch: PendingPatch }) {
  const applying = applyingId === patch.id;
  return (
    <li className="flex min-w-0 flex-col gap-1.5 rounded-md border border-line-soft bg-secondary/40 px-3 py-2.5">
      <p className="font-semibold [overflow-wrap:anywhere]">{patch.summary}</p>
      <p className="text-sm text-muted-foreground">{plural(patch.fileCount, 'file')}</p>
      <div>
        <Button size="sm" disabled={applying} onClick={() => onApply(patch.id)}>
          {applying ? <Loader2 className="animate-spin motion-reduce:animate-none" /> : null}
          {applying ? 'Applying…' : 'Apply'}
        </Button>
      </div>
    </li>
  );
}

/** Pending patches grouped by task. Renders nothing when there are none. */
export function PatchList({ patches, applyingId, onApply }: PatchListProps) {
  if (patches.count === 0) return null;
  const hidden = patches.count - patches.items.length;
  return (
    <div className="flex min-w-0 flex-col gap-2.5">
      <h3 className="text-base font-semibold text-muted-foreground">Patches ({patches.count})</h3>
      {groupByTask(patches.items).map((group) => (
        <div className="flex min-w-0 flex-col gap-1.5" key={group.taskKey}>
          <code className="text-sm text-muted-foreground [overflow-wrap:anywhere]">{taskNumber(group.taskKey)}</code>
          <ul className="flex flex-col gap-2">
            {group.items.map((patch) => (
              <PatchRow key={patch.id} patch={patch} applyingId={applyingId} onApply={onApply} />
            ))}
          </ul>
        </div>
      ))}
      {hidden > 0 ? <p className="pt-1 text-sm text-muted-foreground">+{hidden} more</p> : null}
    </div>
  );
}
