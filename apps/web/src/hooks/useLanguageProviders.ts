import { useEffect, useState } from 'react';
import type { LanguageProviderManifests, LanguageQueryResult } from '@fluid-coding/contracts';
import { codingApi } from '../api/coding';
import { languageFromPath } from '../lib/editor';
import { errorMessage } from '../lib/agentWorkbench';

export interface LanguageProviderState {
  providers: LanguageProviderManifests;
  result: LanguageQueryResult | null;
  error: string | null;
}

const initialState: LanguageProviderState = { providers: [], result: null, error: null };

export function useLanguageProviders(path: string, source: string): LanguageProviderState {
  const [state, setState] = useState<LanguageProviderState>(initialState);

  useEffect(() => {
    codingApi
      .languageProviders()
      .then((providers) => setState((current) => ({ ...current, providers })))
      .catch((error: unknown) => setState((current) => ({ ...current, error: errorMessage(error) })));
  }, []);

  useEffect(() => {
    let active = true;
    const timer = window.setTimeout(() => {
      codingApi
        .languageQuery({
          path,
          source,
          language: languageFromPath(path) ?? undefined,
          symbols: true,
          relations: true,
        })
        .then((result) => {
          if (active) setState((current) => ({ ...current, result, error: null }));
        })
        .catch((error: unknown) => {
          if (active) setState((current) => ({ ...current, error: errorMessage(error) }));
        });
    }, 200);
    return () => {
      active = false;
      window.clearTimeout(timer);
    };
  }, [path, source]);

  return state;
}
