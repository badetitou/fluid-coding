import { useCallback, useEffect, useState } from 'react';
import type { TagCatalog, TagDefinitions, TagError, TagReport } from '@fluid-coding/contracts';
import { ApiRequestError } from '../../api/client';
import { tagsApi } from '../../api/tags';
import { errorMessage } from '../../lib/agentWorkbench';
import { withProvider } from './edit';

export type ReportState =
  | { status: 'loading' }
  | { status: 'ready'; report: TagReport }
  | { status: 'indexing' }
  | { status: 'error'; message: string };

export interface SaveProblem {
  message: string;
  errors: TagError[];
}

export interface TagCatalogState {
  catalog: TagCatalog | null;
  /** The working copy; `catalog.definitions` is what is saved. */
  draft: TagDefinitions | null;
  report: ReportState;
  loadError: string | null;
  saving: boolean;
  saveProblem: SaveProblem | null;
  /** The last provider or adopt action that failed. */
  actionError: string | null;
  busyProvider: string | null;
  setDraft: (next: (current: TagDefinitions) => TagDefinitions) => void;
  reload: () => void;
  reloadReport: () => void;
  save: () => void;
  discard: () => void;
  setProvider: (id: string, enabled: boolean) => void;
  recompute: (id: string) => void;
  adopt: (tagId: string, conceptId: string) => void;
}

/** Loads the catalog and report, holds the working copy, and runs save, provider and adopt actions. */
export function useTagCatalog(): TagCatalogState {
  const [catalog, setCatalog] = useState<TagCatalog | null>(null);
  const [draft, setDraftState] = useState<TagDefinitions | null>(null);
  const [report, setReport] = useState<ReportState>({ status: 'loading' });
  const [loadError, setLoadError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [saveProblem, setSaveProblem] = useState<SaveProblem | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [busyProvider, setBusyProvider] = useState<string | null>(null);
  const [revision, setRevision] = useState(0);

  const loadReport = useCallback(() => {
    setReport({ status: 'loading' });
    tagsApi
      .report()
      .then((next) => setReport({ status: 'ready', report: next }))
      .catch((cause: unknown) => {
        const indexing = cause instanceof ApiRequestError && cause.code === 'model_indexing';
        setReport(indexing ? { status: 'indexing' } : { status: 'error', message: errorMessage(cause) });
      });
  }, []);

  const apply = useCallback(
    (next: TagCatalog) => {
      setCatalog(next);
      setDraftState(next.definitions);
      loadReport();
    },
    [loadReport],
  );

  useEffect(() => {
    let live = true;
    setLoadError(null);
    tagsApi
      .catalog()
      .then((next) => {
        if (live) apply(next);
      })
      .catch((cause: unknown) => {
        if (live) setLoadError(errorMessage(cause));
      });
    return () => {
      live = false;
    };
  }, [apply, revision]);

  const run = useCallback((work: () => Promise<void>) => {
    setActionError(null);
    work().catch((cause: unknown) => setActionError(errorMessage(cause)));
  }, []);

  /** After the server changed a provider: new catalog, same working copy except the provider switches. */
  const refreshKeepingDraft = useCallback(async () => {
    const next = await tagsApi.catalog();
    setCatalog(next);
    setDraftState((current) => (current ? { ...current, providers: next.definitions.providers } : next.definitions));
    loadReport();
  }, [loadReport]);

  return {
    catalog,
    draft,
    report,
    loadError,
    saving,
    saveProblem,
    actionError,
    busyProvider,
    setDraft: (change) => {
      setSaveProblem(null);
      setDraftState((current) => (current ? change(current) : current));
    },
    reload: () => setRevision((current) => current + 1),
    reloadReport: loadReport,
    save: () => {
      if (!draft) return;
      setSaving(true);
      setSaveProblem(null);
      tagsApi
        .save(draft)
        .then((result) => {
          if (result.ok) apply(result.catalog);
          else setSaveProblem({ message: result.message, errors: result.errors });
        })
        .catch((cause: unknown) => setSaveProblem({ message: errorMessage(cause), errors: [] }))
        .finally(() => setSaving(false));
    },
    discard: () => {
      setSaveProblem(null);
      setDraftState(catalog?.definitions ?? null);
    },
    setProvider: (id, enabled) => {
      setBusyProvider(id);
      run(async () => {
        try {
          await tagsApi.setProvider(id, enabled);
          setDraftState((current) => (current ? withProvider(current, id, enabled) : current));
          await refreshKeepingDraft();
        } finally {
          setBusyProvider(null);
        }
      });
    },
    recompute: (id) => {
      setBusyProvider(id);
      run(async () => {
        try {
          await tagsApi.recompute(id);
          await refreshKeepingDraft();
        } finally {
          setBusyProvider(null);
        }
      });
    },
    adopt: (tagId, conceptId) => run(async () => apply(await tagsApi.adopt(tagId, conceptId))),
  };
}
