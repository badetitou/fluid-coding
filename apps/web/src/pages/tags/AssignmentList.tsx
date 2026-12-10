import type { TagAssignment } from '@fluid-coding/contracts';

interface AssignmentListProps {
  title: string;
  items: readonly TagAssignment[];
  /** What a row says about the entity: manual rows say "manual", exclusions say what they cut. */
  label: string;
  orphans: readonly TagAssignment[];
  addLabel: string;
  onAdd: () => void;
  onRemove: (item: TagAssignment) => void;
}

const isOrphan = (orphans: readonly TagAssignment[], item: TagAssignment) =>
  orphans.some((orphan) => orphan.tagId === item.tagId && orphan.entity === item.entity);

/** Manual assignments or exclusions of one tag; an entity the Model no longer has is flagged an orphan. */
export function AssignmentList({ title, items, label, orphans, addLabel, onAdd, onRemove }: AssignmentListProps) {
  return (
    <>
      <h3 className="tags-eyebrow">
        {title} ({items.length})
      </h3>
      {items.length === 0 ? (
        <p className="tags-hint">None.</p>
      ) : (
        <ul className="tags-list tags-assignments">
          {items.map((item) => (
            <li key={item.entity}>
              <code className="tags-entity">{item.entity}</code>
              {isOrphan(orphans, item) ? (
                <span className="tags-pill tags-pill-bad">orphan: entity no longer exists</span>
              ) : (
                <span className="tags-pill">{label}</span>
              )}
              <button
                type="button"
                className="btn btn-small"
                aria-label={`Remove ${item.entity}`}
                onClick={() => onRemove(item)}
              >
                Remove
              </button>
            </li>
          ))}
        </ul>
      )}
      <div className="tags-row">
        <button type="button" className="btn btn-small" onClick={onAdd}>
          {addLabel}
        </button>
      </div>
    </>
  );
}
