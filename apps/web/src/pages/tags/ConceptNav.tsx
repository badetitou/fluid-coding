import type { TagReport } from '@fluid-coding/contracts';
import { TagSwatch } from '../../components/TagSwatch';
import { plural, tagSource, type ConceptView } from './model';
import type { Selection } from './selection';

interface ConceptNavProps {
  views: readonly ConceptView[];
  selection: Selection;
  /** The saved report; counts are blank until it is ready. */
  report: TagReport | null;
  onSelect: (selection: Selection) => void;
  onAddTag: (conceptId: string, conceptName: string) => void;
  onAddConcept: () => void;
}

/** Concepts and their tags as one keyboard-reachable list; the current one carries `aria-current`. */
export function ConceptNav({ views, selection, report, onSelect, onAddTag, onAddConcept }: ConceptNavProps) {
  const counts = new Map(report?.concepts.flatMap((c) => c.tags).map((count) => [count.tagId, count.carriers]) ?? []);
  return (
    <nav className="panel tags-nav" aria-label="Tag concepts and tags">
      {views.map(({ concept, tags, provided }) => (
        <section key={concept.id} className="tags-concept">
          <button
            type="button"
            className="tags-nav-btn tags-nav-concept"
            aria-current={selection.conceptId === concept.id && !selection.tagId ? 'true' : undefined}
            onClick={() => onSelect({ conceptId: concept.id, tagId: null })}
          >
            <span className="tags-nav-name">{concept.name}</span>
            {provided ? <span className="tags-pill tags-pill-plugin">plugin</span> : null}
            <span className="tags-hint">
              {concept.mode} · {plural(tags.length, 'tag', 'tags')}
            </span>
          </button>
          <ul className="tags-list tags-nav-tags">
            {tags.map((tag) => (
              <li key={tag.id}>
                <button
                  type="button"
                  className="tags-nav-btn"
                  aria-current={selection.tagId === tag.id ? 'true' : undefined}
                  onClick={() => onSelect({ conceptId: concept.id, tagId: tag.id })}
                >
                  <TagSwatch tag={tag} />
                  <span className="tags-nav-name">{tag.name}</span>
                  <span className="tags-hint">
                    {tagSource(tag)}
                    {counts.has(tag.id) ? ` · ${counts.get(tag.id)}` : ''}
                  </span>
                </button>
              </li>
            ))}
          </ul>
          {provided ? null : (
            <button type="button" className="btn btn-small" onClick={() => onAddTag(concept.id, concept.name)}>
              + Tag in {concept.name.length > 20 ? `${concept.name.slice(0, 19)}…` : concept.name}
            </button>
          )}
        </section>
      ))}
      <button type="button" className="btn" onClick={onAddConcept}>
        + New concept
      </button>
    </nav>
  );
}
