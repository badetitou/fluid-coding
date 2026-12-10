import type { Now } from '@fluid-coding/contracts';
import { needsYouCount, needsYouEmpty } from '../../pages/now/model';
import { Panel } from '../Panel';
import { Fold } from './Fold';
import { PatchList } from './PatchList';
import { QueueRows } from './QueueRows';

interface NeedsYouBlockProps {
  now: Now;
  applyingId: string | null;
  onApply: (patchId: string) => void;
}

const ANCHOR = 'now-to-review';

/** Block 2: pending patches, proposed tags and tasks in review; folds to a line when none wait. */
export function NeedsYouBlock({ now, applyingId, onApply }: NeedsYouBlockProps) {
  if (needsYouEmpty(now)) {
    return <Fold id={ANCHOR} title="Needs you" text="Nothing waiting for review." />;
  }
  const count = needsYouCount(now);
  return (
    <div id={ANCHOR} className="scroll-mt-3">
      <Panel title="Needs you" subtitle={`${count} to review`} className="min-w-0">
        <div className="flex flex-col gap-4">
          <PatchList patches={now.toReview.patches} applyingId={applyingId} onApply={onApply} />
          <QueueRows queue={now.reviewQueue} />
        </div>
      </Panel>
    </div>
  );
}
