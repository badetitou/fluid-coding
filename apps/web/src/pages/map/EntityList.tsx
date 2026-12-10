import { TagSwatch } from './TagBadge';
import { changeChip, childrenOf, stateOf, tagLabel, type MapData, type MapNode } from './model';

interface ListProps {
  map: MapData;
  showChanges: boolean;
  selected: string | null;
  onSelect: (key: string | null) => void;
  onToggle: (key: string) => void;
}

interface RowProps {
  node: MapNode;
  level: number;
  children: ReadonlyMap<string, MapNode[]>;
  list: ListProps;
}

function Row({ node, level, children, list }: RowProps) {
  const { map, showChanges, selected, onSelect, onToggle } = list;
  const tagMode = map.mode === 'tag';
  const state = stateOf(node, tagMode);
  const label = node.kind === 'tag' ? tagLabel(node.name) : node.name;
  const chip = changeChip(node, tagMode, showChanges) ?? (showChanges && node.changed ? 'Δ changed' : null);
  const below = children.get(node.key) ?? [];
  return (
    <li role="treeitem" aria-level={level} aria-expanded={state === 'leaf' ? undefined : state === 'open'} aria-selected={selected === node.key}>
      <div className="map-row">
        {state === 'leaf' ? (
          <span className="map-row-gap" />
        ) : (
          <button
            type="button"
            className="map-row-toggle"
            aria-expanded={state === 'open'}
            aria-label={`${state === 'open' ? 'Collapse' : 'Expand'} ${label}`}
            onClick={() => onToggle(node.key)}
          >
            <svg viewBox="0 0 10 10" aria-hidden="true" focusable="false">
              <path d="M3 1l4 4-4 4" />
            </svg>
          </button>
        )}
        <button type="button" className="map-row-pick" aria-current={selected === node.key || undefined} onClick={() => onSelect(node.key)}>
          {node.tags.slice(0, 3).map((tag) => (
            <TagSwatch key={tag.tagId} tag={tag} size={12} />
          ))}
          {node.tags.length > 3 ? <span className="map-fine">+{node.tags.length - 3}</span> : null}
          <span className="map-row-name">{label}</span>
          <span className="map-fine">{node.kind === 'tag' ? `${node.size} entities` : node.kind}</span>
          {chip ? <span className="map-row-changed">{chip}</span> : null}
        </button>
      </div>
      {below.length > 0 ? (
        <ul role="group">
          {below.map((child) => (
            <Row key={child.key} node={child} level={level + 1} children={children} list={list} />
          ))}
        </ul>
      ) : null}
    </li>
  );
}

/** Every drawn box as a tree: the keyboard and screen reader alternative to the graph. */
export function EntityList(props: ListProps) {
  const children = childrenOf(props.map.nodes);
  const top = children.get('') ?? [];
  return (
    <ul className="map-tree" role="tree" aria-label="Entities">
      {top.length === 0 ? <li className="map-fine">No entities. Choose a seed.</li> : null}
      {top.map((node) => (
        <Row key={node.key} node={node} level={1} children={children} list={props} />
      ))}
    </ul>
  );
}
