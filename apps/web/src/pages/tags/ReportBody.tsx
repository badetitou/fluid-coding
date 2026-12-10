import type { Tag } from '@fluid-coding/contracts';
import { plural, type ConceptView } from './model';
import type { PreviewActions } from './PreviewPane';
import type { ReportState } from './useTagCatalog';

interface ReportBodyProps {
  view: ConceptView;
  tag: Tag | null;
  report: ReportState;
  actions: PreviewActions;
}

const nameOf = (view: ConceptView, id: string): string => view.tags.find((t) => t.id === id)?.name ?? id;

/** Counts, conflicts, entities no tag reaches, and orphans, for the saved definitions. */
export function ReportBody({ view, tag, report, actions }: ReportBodyProps) {
  if (report.status === 'loading') {
    return (
      <div className="tags-skeleton" aria-hidden="true">
        <i />
        <i />
        <i />
      </div>
    );
  }
  if (report.status === 'indexing') {
    return <p className="tags-warn">The Model is still indexing; counts appear when it is ready.</p>;
  }
  if (report.status === 'error') {
    return (
      <>
        <p className="tags-error" role="alert">The preview failed: {report.message}</p>
        <button type="button" className="btn btn-small" onClick={actions.retry}>
          Retry
        </button>
      </>
    );
  }
  const concept = report.report.concepts.find((c) => c.conceptId === view.concept.id);
  const counts = concept?.tags ?? [];
  const mine = tag ? counts.find((c) => c.tagId === tag.id) : undefined;
  const orphans = report.report.orphans.filter((o) => view.tags.some((t) => t.id === o.tagId));
  const conflicts = (concept?.conflicts ?? []).filter((c) => !tag || c.tagIds.includes(tag.id));
  return (
    <>
      {tag ? (
        <div className="tags-stat">
          <div><b>{mine?.carriers ?? 0}</b><span>carry the tag</span></div>
          <div><b>{mine?.own ?? 0}</b><span>own (rule or manual)</span></div>
          <div><b>{mine?.inherited ?? 0}</b><span>inherited</span></div>
          <div><b>{mine?.manual ?? 0}</b><span>manual</span></div>
        </div>
      ) : (
        <div className="tags-stat">
          {counts.slice(0, 6).map((count) => (
            <div key={count.tagId}><b>{count.carriers}</b><span>{nameOf(view, count.tagId)}</span></div>
          ))}
        </div>
      )}
      {!tag && counts.length > 6 ? <p className="tags-hint">{counts.length - 6} more tags: select one to see its counts.</p> : null}
      <h3 className="tags-eyebrow">Conflicts ({conflicts.length})</h3>
      {conflicts.length > 0 ? (
        <>
          <ul className="tags-list">
            {conflicts.slice(0, 4).map((conflict) => (
              <li key={conflict.entity}>
                <code className="tags-entity" title={conflict.entity}>{conflict.entity}</code>
                <span className="tags-pill tags-pill-mid">matched by {conflict.tagIds.map((id) => nameOf(view, id)).join(' + ')}</span>
              </li>
            ))}
          </ul>
          <p className="tags-hint">The first by precedence wins. Reorder tags or narrow a rule to resolve.</p>
        </>
      ) : (
        <p className="tags-hint">
          {view.concept.mode === 'multi' ? 'Multi concept: overlaps are allowed.' : 'No entity is matched by several tags.'}
        </p>
      )}
      <h3 className="tags-eyebrow">Matched by no tag ({concept?.unmatched ?? 0})</h3>
      <ul className="tags-list">
        {(concept?.unmatchedSample ?? []).map((key) => (
          <li key={key}><code className="tags-entity" title={key}>{key}</code></li>
        ))}
      </ul>
      <h3 className="tags-eyebrow">Orphans ({orphans.length})</h3>
      {orphans.length > 0 ? (
        <>
          <p className="tags-hint">Manual tags and exclusions on entities that no longer exist.</p>
          <button type="button" className="btn btn-small" onClick={actions.cleanOrphans}>
            Clean up {plural(orphans.length, 'orphan', 'orphans')}
          </button>
        </>
      ) : (
        <p className="tags-hint">None.</p>
      )}
    </>
  );
}
