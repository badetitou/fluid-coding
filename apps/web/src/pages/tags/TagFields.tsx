import type { Tag, TagDefinitions } from '@fluid-coding/contracts';
import { TagSwatch } from '../../components/TagSwatch';
import { patchTag } from './edit';
import { COLOR_CHOICES, PATTERN_NAMES } from './model';

interface TagFieldsProps {
  tag: Tag;
  /** Generated and provided tags cannot be edited. */
  readOnly: boolean;
  edit: (change: (current: TagDefinitions) => TagDefinitions) => void;
}

/** Name, colour, pattern cue (the non-colour signal) and description of one tag. */
export function TagFields({ tag, readOnly, edit }: TagFieldsProps) {
  const patch = (change: Partial<Tag>) => edit((defs) => patchTag(defs, tag.id, change));
  return (
    <>
      <label className="tags-field">
        Name
        <input type="text" value={tag.name} disabled={readOnly} onChange={(e) => patch({ name: e.target.value })} />
      </label>
      <div className="tags-row tags-row-end">
        <label className="tags-field">
          Colour
          <select value={tag.color} disabled={readOnly} onChange={(e) => patch({ color: e.target.value })}>
            {COLOR_CHOICES.map(([value, label]) => (
              <option key={value} value={value}>
                {label}
              </option>
            ))}
          </select>
        </label>
        <label className="tags-field">
          Pattern (non-colour cue)
          <select value={tag.pattern} disabled={readOnly} onChange={(e) => patch({ pattern: Number(e.target.value) })}>
            {PATTERN_NAMES.map((label, index) => (
              <option key={label} value={index}>
                {label}
              </option>
            ))}
          </select>
        </label>
        <TagSwatch tag={tag} size={26} />
      </div>
      <label className="tags-field">
        Description
        <textarea value={tag.description} disabled={readOnly} onChange={(e) => patch({ description: e.target.value })} />
      </label>
    </>
  );
}
