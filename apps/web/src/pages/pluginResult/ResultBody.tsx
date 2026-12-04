import { useMemo } from 'react';
import { Disclosure } from '../../components/Disclosure';
import { EmptyState } from '../../components/EmptyState';
import { MetricsView } from './MetricsView';
import { TableView } from './TableView';
import { TreeView } from './TreeView';
import { buildTree, describeData } from './model';

/** A ready answer: its `metrics` or `table` shape, an empty message, or the JSON tree. */
export function ResultBody({ data }: { data: unknown }) {
  const display = useMemo(() => describeData(data), [data]);
  const shaped = display.kind === 'metrics' || display.kind === 'table';
  // Built once per answer, and only when a shape sits above it: the raw data is one click away.
  const raw = useMemo(() => (shaped ? buildTree(data) : null), [data, shaped]);
  if (display.kind === 'empty') return <EmptyState role="status" title="Nothing to show" detail={display.reason} />;
  if (display.kind === 'tree') return <TreeView tree={display.tree} />;
  return (
    <>
      {display.kind === 'metrics' ? <MetricsView items={display.items} total={display.total} /> : <TableView {...display} />}
      <Disclosure label="Raw data" note="what the plugin answered, trimmed">
        {raw ? <TreeView tree={raw} /> : null}
      </Disclosure>
    </>
  );
}
