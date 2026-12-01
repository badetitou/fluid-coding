import { Link } from 'react-router-dom';
import type { Now } from '@fluid-coding/contracts';
import { reviewHref } from '../../layout/reviewScope';
import { groupByTask } from '../../pages/now/reviewGroups';
import { changesHref } from '../../pages/changes/model';

type Patches = Now['toReview']['patches'];
type PendingPatch = Patches['items'][number];

interface ReviewCardProps {
  patches: Patches;
  applyingId: string | null;
  onApply: (patchId: string) => void;
}

const CHECKS_LINE = 'checks: main checkout (worktree checks not available yet)';

function plural(count: number, singular: string, pluralForm = `${singular}s`): string {
  return `${count} ${count === 1 ? singular : pluralForm}`;
}

function PatchRow({
  patch,
  applyingId,
  onApply,
}: {
  patch: PendingPatch;
  applyingId: string | null;
  onApply: (patchId: string) => void;
}) {
  const applying = applyingId === patch.id;
  return (
    <li className="now-patch">
      <p className="now-patch-summary">{patch.summary}</p>
      <p className="muted">{plural(patch.fileCount, 'file')}</p>
      <div className="now-actions">
        <Link
          to={reviewHref({ kind: 'task', value: patch.taskKey })}
          className="btn btn-primary btn-small"
        >
          Review
        </Link>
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

export function ReviewCard({ patches, applyingId, onApply }: ReviewCardProps) {
  const groups = groupByTask(patches.items);
  const hidden = patches.count - patches.items.length;

  return (
    <section id="now-to-review" className="panel now-review" aria-labelledby="now-review-title">
      <header className="panel-head">
        <div className="panel-heading">
          <h2 className="panel-title" id="now-review-title">
            <span className="now-marker">4</span>
            To review
          </h2>
          <p className="panel-subtitle">{plural(patches.count, 'patch', 'patches')}</p>
        </div>
      </header>
      <div className="panel-body">
        {patches.count === 0 ? (
          <p className="now-empty-text now-empty-good">Nothing waiting for review.</p>
        ) : (
          groups.map((group) => (
            <div className="now-group" key={group.taskKey}>
              <code className="now-group-key">{group.taskKey}</code>
              <ul className="now-patches">
                {group.items.map((patch) => (
                  <PatchRow
                    key={patch.id}
                    patch={patch}
                    applyingId={applyingId}
                    onApply={onApply}
                  />
                ))}
              </ul>
            </div>
          ))
        )}
        {hidden > 0 ? <p className="now-more muted">+{hidden} more</p> : null}
        <p className="now-checks muted">{CHECKS_LINE}</p>
      </div>
    </section>
  );
}
