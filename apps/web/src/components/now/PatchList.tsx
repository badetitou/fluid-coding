import type { Now } from '@fluid-coding/contracts';
import { announceShowChanges } from '../../lib/agentEvents';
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
    <li className="now-patch">
      <p className="now-patch-summary">{patch.summary}</p>
      <p className="muted">{plural(patch.fileCount, 'file')}</p>
      <div className="now-actions">
        <button type="button" className="btn btn-primary btn-small" onClick={announceShowChanges}>
          Review
        </button>
        <button
          type="button"
          className="btn btn-small"
          disabled={applying}
          onClick={() => onApply(patch.id)}
        >
          {applying ? 'Applying…' : 'Apply'}
        </button>
      </div>
    </li>
  );
}

/** Pending patches grouped by task. Renders nothing when there are none. */
export function PatchList({ patches, applyingId, onApply }: PatchListProps) {
  if (patches.count === 0) return null;
  const hidden = patches.count - patches.items.length;
  return (
    <div className="now-sub">
      <h3 className="now-sub-title">Patches ({patches.count})</h3>
      {groupByTask(patches.items).map((group) => (
        <div className="now-group" key={group.taskKey}>
          <code className="now-group-key">{taskNumber(group.taskKey)}</code>
          <ul className="now-patches">
            {group.items.map((patch) => (
              <PatchRow key={patch.id} patch={patch} applyingId={applyingId} onApply={onApply} />
            ))}
          </ul>
        </div>
      ))}
      {hidden > 0 ? <p className="now-more">+{hidden} more</p> : null}
    </div>
  );
}
