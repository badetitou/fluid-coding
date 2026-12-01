import type { Now } from '@fluid-coding/contracts';
import { needsYouCount, needsYouEmpty } from '../../pages/now/model';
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
    <section id={ANCHOR} className="panel now-block" aria-labelledby="now-needs-title" tabIndex={-1}>
      <header className="panel-head">
        <div className="panel-heading">
          <h2 className="panel-title" id="now-needs-title">Needs you</h2>
          <p className="panel-subtitle">{count} to review</p>
        </div>
      </header>
      <div className="panel-body now-needs">
        <PatchList patches={now.toReview.patches} applyingId={applyingId} onApply={onApply} />
        <QueueRows queue={now.reviewQueue} />
      </div>
    </section>
  );
}
