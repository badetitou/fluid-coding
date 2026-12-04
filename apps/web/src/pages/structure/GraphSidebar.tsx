import { NodeDetails } from './NodeDetails';
import { VirtualList } from './VirtualList';
import { cellTitle, type GraphModel } from './graphModel';
import type { ImpactMark } from './model';

interface SidebarProps {
  model: GraphModel;
  selection: { box: number; node: number };
  cellMarks: Map<string, ImpactMark> | null;
  nodeMark: ImpactMark | null;
  onPickBox: (box: number) => void;
  onPickNode: (node: number) => void;
}

/** The keyboard path through the graph: every cell in a list, and the details of the chosen entity. */
export function GraphSidebar({ model, selection, cellMarks, nodeMark, onPickBox, onPickNode }: SidebarProps) {
  const { boxes } = model.layout;
  return (
    <aside className="graph-side" aria-label="Cells and entity details">
      <h3>Cells <span className="inspector-count">{boxes.length}</span></h3>
      <VirtualList
        items={boxes}
        rowHeight={32}
        label="Cells of the graph"
        selected={selection.box}
        onActivate={(_, index) => onPickBox(index)}
        renderRow={(box) => {
          const mark = cellMarks?.get(box.cellId);
          return (
            <>
              <span className="inspector-member" title={box.cellId}>{cellTitle(box.cellId)}</span>
              {mark ? <span className="mgrid-mark" data-impact={mark.status}>{mark.status === 'changed' ? 'Δ' : `+${mark.distance}`}</span> : null}
              <span className="inspector-lang">{box.nodes.length}</span>
            </>
          );
        }}
      />
      {selection.node >= 0 ? (
        <NodeDetails model={model} node={selection.node} mark={nodeMark} onPick={onPickNode} />
      ) : (
        <p className="structure-note">Select an entity on the canvas to see what it uses and what uses it.</p>
      )}
    </aside>
  );
}
