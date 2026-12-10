import { useEffect, useState } from 'react';
import { tagsApi } from '../../api/tags';
import { looksOf, type TagLooks } from './model';

const NONE: TagLooks = new Map();

/** The tag definitions of the project, as looks. A failure keeps the map readable with hash looks. */
export function useTagDefinitions(): TagLooks {
  const [looks, setLooks] = useState<TagLooks>(NONE);
  useEffect(() => {
    let live = true;
    tagsApi.catalog().then(
      (catalog) => {
        if (live) setLooks(looksOf(catalog));
      },
      () => {
        if (live) setLooks(NONE);
      },
    );
    return () => {
      live = false;
    };
  }, []);
  return looks;
}
