import { EmptyState } from '../../components/EmptyState';

/** Placeholder for the `structure-graph` kind until its content lands; it is not a blank screen. */
export function StructureGraphPending() {
  return <EmptyState title="Structure graph" detail="The dependency graph of this change is not available yet." />;
}
