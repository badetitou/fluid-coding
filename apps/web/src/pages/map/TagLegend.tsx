import { TagSwatch } from './TagBadge';
import { plural, type LegendEntry } from './model';

/** Which tags are in view, with how many boxes carry each. Name, count and swatch: never colour alone. */
export function TagLegend({ entries }: { entries: readonly LegendEntry[] }) {
  if (entries.length === 0) return null;
  return (
    <ul className="map-legend" aria-label="Tag legend">
      {entries.map((entry) => (
        <li key={entry.tagId} className="map-lg" title={plural(entry.count, 'box', 'boxes')}>
          <TagSwatch tag={{ tagId: entry.tagId, conceptId: '', origin: 'own' }} size={12} />
          <span className="map-lg-name">{entry.label}</span>
          <small>{entry.count}</small>
        </li>
      ))}
    </ul>
  );
}

/** What the marks on the canvas mean, in words. */
export function MapKeys() {
  return (
    <p className="map-keys">
      <span>
        <i className="map-sw map-sw-dashed" />
        <b>Dashed</b> expandable
      </span>
      <span>
        <i className="map-sw map-sw-changed" />
        <b>Double green border and Δ</b> changed leaf; <b>Δ N changed</b> chip on boxes
      </span>
      <span>
        <b>Patterned</b> slice: own tag
      </span>
      <span>
        <b>Hollow ring</b> slice: inherited from a container
      </span>
      <span>
        <b>Faint edge</b> passes behind another box
      </span>
      <span>
        <b>Line width</b> relation weight
      </span>
    </p>
  );
}
