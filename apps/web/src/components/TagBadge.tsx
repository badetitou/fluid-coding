import type { Tag, TagOrigin } from '@fluid-coding/contracts';
import { TagSwatch } from './TagSwatch';

interface TagBadgeProps {
  tag: Pick<Tag, 'name' | 'color' | 'pattern'>;
  /** Where the tag on this entity comes from; `inherited` is drawn hollow. */
  origin?: TagOrigin;
}

const ORIGIN_WORDS: Record<TagOrigin, string> = {
  own: 'assigned by hand',
  rule: 'from a rule',
  provided: 'from a plugin',
  inherited: 'inherited from a container',
};

/** The tag as other pages show it: a swatch (colour and pattern) and its name. */
export function TagBadge({ tag, origin = 'own' }: TagBadgeProps) {
  return (
    <span className="tag-badge" data-origin={origin} title={`${tag.name}, ${ORIGIN_WORDS[origin]}`}>
      <TagSwatch tag={tag} hollow={origin === 'inherited'} size={12} />
      <span className="tag-badge-name">{tag.name}</span>
    </span>
  );
}
