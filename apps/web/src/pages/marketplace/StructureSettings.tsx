import { ShowAllNodesSwitch } from '../../components/ShowAllNodesSwitch';
import { useShowAllNodes } from '../../hooks/useShowAllNodes';

/** Structure's project option: the same Show all nodes choice as the graph toolbar, saved to this project. */
export function StructureSettings() {
  const showAll = useShowAllNodes();
  return (
    <div className="grid gap-2">
      <ShowAllNodesSwitch
        checked={showAll.showAll}
        disabled={!showAll.ready || showAll.saving}
        error={showAll.error}
        onChange={showAll.setShowAll}
      />
      <p className="m-0 text-sm text-muted-foreground">
        Draws every entity in the Structure graph instead of stopping at the cap. Large models may be slow to lay out and
        render. The choice applies to this project only.
      </p>
    </div>
  );
}
