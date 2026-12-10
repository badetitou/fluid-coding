import { TagSwatch } from './TagBadge';
import { lookOf, panelRows, type MapNode } from './model';
import { useTagLooks } from './TagLooksContext';

/**
 * The selected entity. A placeholder for the Inspector built in badetitou/fluid-coding#322: it shows key,
 * kind, file and tags, and nothing else. It is a live region, so a selection is announced.
 */
export function MapPanel({ node }: { node: MapNode | null }) {
  const looks = useTagLooks();
  return (
    <aside className="map-panel" aria-label="Selected entity (placeholder)" aria-live="polite" data-empty={node === null}>
      <div>
        <span className="map-ph">Placeholder</span> <span className="map-fine">The Inspector comes from another feature.</span>
      </div>
      {node === null ? (
        <>
          <h2>Nothing selected</h2>
          <p className="map-fine">Select a box or a row of the entity list to see its key, kind, file and tags here. Escape clears it.</p>
        </>
      ) : (
        <>
          <h2>{node.name}</h2>
          <dl className="map-kv">
            {panelRows(node).map((row) => (
              <div key={row.label}>
                <dt>{row.label}</dt>
                <dd>{row.value}</dd>
              </div>
            ))}
          </dl>
          <div>
            <div className="map-fine">Tags ({node.tags.length})</div>
            <ul className="map-tags">
              {node.tags.length === 0 ? <li className="map-fine">No tags</li> : null}
              {node.tags.map((tag) => (
                <li key={tag.tagId}>
                  <TagSwatch tag={tag} />
                  <b>{lookOf(looks, tag.tagId).label}</b>
                  <span className="map-fine">{tag.origin === 'inherited' ? 'inherited' : `own, ${tag.origin}`}</span>
                </li>
              ))}
            </ul>
          </div>
        </>
      )}
    </aside>
  );
}
