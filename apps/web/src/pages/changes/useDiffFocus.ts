import { useEffect, useMemo } from 'react';
import { useLocation, useSearchParams } from 'react-router-dom';
import { focusFromSearch, type DiffFocus } from '../../components/diff/model';

/**
 * A link into the diff (`?file=&line=&side=`, from a finding) selects that file when the change holds it;
 * the diff scrolls to the line. A path the change does not hold is left to the diff to explain.
 */
export function useDiffFocus(paths: readonly string[], select: (path: string) => void): DiffFocus | null {
  const [search] = useSearchParams();
  const { key } = useLocation();
  const focus = useMemo(() => focusFromSearch(search, key), [search, key]);
  useEffect(() => {
    if (focus && paths.includes(focus.path)) select(focus.path);
  }, [focus, paths, select]);
  return focus;
}
