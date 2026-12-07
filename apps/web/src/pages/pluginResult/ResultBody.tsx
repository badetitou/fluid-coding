import { lazy, Suspense, useMemo } from 'react';
import { pluginFindingsSchema } from '@fluid-coding/contracts';
import { Disclosure } from '../../components/Disclosure';
import { EmptyState } from '../../components/EmptyState';
import { MetricsView } from './MetricsView';
import { TableView } from './TableView';
import { TreeView } from './TreeView';
import { buildTree, describeData, linkedSummary } from './model';
import { describeReviewShape } from './shapes';

// The review shapes are separate chunks: a page that never shows one never loads them.
const GroupsView = lazy(() => import('./GroupsView').then((m) => ({ default: m.GroupsView })));
const AnnotationsView = lazy(() => import('./AnnotationsView').then((m) => ({ default: m.AnnotationsView })));
const FindingsPanel = lazy(() => import('./findings/FindingsPanel').then((m) => ({ default: m.FindingsPanel })));

/** A ready answer: a review, `metrics` or `table` shape, an empty message, or the JSON tree. */
export function ResultBody({ data }: { data: unknown }) {
  const review = useMemo(() => describeReviewShape(data), [data]);
  const display = useMemo(() => (review ? null : describeData(data)), [data, review]);
  // Memoised: the panel reads the ledger again whenever its answer is a new object.
  const findings = useMemo(() => (review?.kind === 'findings' ? pluginFindingsSchema.parse(data) : null), [data, review]);
  const summary = useMemo(() => linkedSummary(data), [data]);
  const shaped = review !== null || display?.kind === 'metrics' || display?.kind === 'table';
  // Built once per answer, and only when a shape sits above it: the raw data is one click away.
  const raw = useMemo(() => (shaped ? buildTree(data) : null), [data, shaped]);
  if (display?.kind === 'empty') return <EmptyState role="status" title="Nothing to show" detail={display.reason} />;
  if (display?.kind === 'tree') return <TreeView tree={display.tree} />;
  return (
    <>
      <Suspense fallback={<p className="pr-note" role="status">Loading the view…</p>}>
        {review?.kind === 'groups' ? <GroupsView display={review} /> : null}
        {review?.kind === 'annotations' ? <AnnotationsView display={review} /> : null}
        {review?.kind === 'findings' && findings ? <FindingsPanel answer={findings} display={review} /> : null}
      </Suspense>
      {display?.kind === 'metrics' ? <MetricsView items={display.items} total={display.total} /> : null}
      {display?.kind === 'table' && summary ? <p className="pr-note">{summary}</p> : null}
      {display?.kind === 'table' ? <TableView {...display} /> : null}
      <Disclosure label="Raw data" note="what the plugin answered, trimmed">
        {raw ? <TreeView tree={raw} /> : null}
      </Disclosure>
    </>
  );
}
