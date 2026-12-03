import { useEffect, useState } from 'react';
import type { StructureMatrix } from '@fluid-coding/contracts';
import { structureApi } from '../../api/structure';
import { failureOf, type StructureFailure } from './model';

export type MatrixState =
  | { status: 'loading' }
  | { status: 'ready'; matrix: StructureMatrix }
  | { status: 'error'; failure: StructureFailure };

/** Reads the matrix once when the tab opens. The server caches it per clean commit. */
export function useStructureMatrix(): MatrixState {
  const [state, setState] = useState<MatrixState>({ status: 'loading' });
  useEffect(() => {
    let current = true;
    structureApi
      .matrix()
      .then((matrix) => current && setState({ status: 'ready', matrix }))
      .catch((error: unknown) => current && setState({ status: 'error', failure: failureOf(error) }));
    return () => {
      current = false;
    };
  }, []);
  return state;
}
