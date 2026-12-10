import { createContext, useContext } from 'react';
import { lookOf, type TagLook, type TagLooks } from './model';

/** The looks of the project's tags, from the tag definitions; empty until they load. */
export const TagLooksContext = createContext<TagLooks>(new Map());

/** The look of one tag id (its name, colour and pattern), with a stable fallback for an undefined tag. */
export function useTagLook(tagId: string): TagLook {
  return lookOf(useContext(TagLooksContext), tagId);
}

export function useTagLooks(): TagLooks {
  return useContext(TagLooksContext);
}
