import { useEffect, useState } from 'react';
import { millerSchema, type Miller } from '@fluid-coding/contracts';
import { apiMode, getJson } from '../api/client';
import type { MillerSelection } from '../lib/code';

export type MillerState =
  | { status: 'loading' }
  | { status: 'error'; message: string }
  | { status: 'ready'; listing: Miller };

/** Query string for `/api/miller`: only the package and class the user picked. */
export function millerQuery(selection: MillerSelection): string {
  const params = new URLSearchParams();
  if (selection.package !== null) params.set('package', selection.package);
  if (selection.classKey !== null) params.set('class', selection.classKey);
  const query = params.toString();
  return query === '' ? '' : `?${query}`;
}

/** The miller listing for the current selection, refetched when the package or class changes. */
export function useMiller(selection: MillerSelection): MillerState {
  const query = millerQuery(selection);
  const [state, setState] = useState<MillerState>({ status: 'loading' });

  useEffect(() => {
    let active = true;
    const load: Promise<Miller> =
      apiMode === 'mock'
        ? import('../data/mockMiller').then((module) =>
            module.mockMillerListing(new URLSearchParams(query)),
          )
        : getJson<unknown>(`/miller${query}`).then((value) => millerSchema.parse(value));
    load.then(
      (listing) => {
        if (active) setState({ status: 'ready', listing });
      },
      (error: unknown) => {
        if (active) {
          setState({
            status: 'error',
            message: error instanceof Error ? error.message : 'unknown error',
          });
        }
      },
    );
    return () => {
      active = false;
    };
  }, [query]);

  return state;
}
