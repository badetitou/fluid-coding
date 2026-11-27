import { useCallback, useEffect, useMemo, useState } from 'react';
import type { Team } from '@fluid-coding/contracts';
import { codingApi } from '../api/coding';
import { teamsApi } from '../api/teams';
import { errorMessage } from '../lib/agentWorkbench';
import { isDirty, settleDraft, validateTeams, type ProviderChoice } from './model';

export interface TeamsController {
  loading: boolean;
  /** Load failure: the draft is not trustworthy, so the panel offers a retry instead. */
  loadError: string | null;
  saveError: string | null;
  draft: Team[];
  providers: ProviderChoice[];
  problems: Record<string, string>;
  dirty: boolean;
  saving: boolean;
  saved: boolean;
  edit(next: Team[]): void;
  save(): void;
  reload(): void;
}

/** Loads teams and the agent registry, keeps an unsaved draft, saves through PUT /api/teams. */
export function useTeams(): TeamsController {
  const [saved, setSaved] = useState<Team[]>([]);
  const [draft, setDraft] = useState<Team[]>([]);
  const [providers, setProviders] = useState<ProviderChoice[]>([]);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [saveError, setSaveError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [justSaved, setJustSaved] = useState(false);
  const [revision, setRevision] = useState(0);

  useEffect(() => {
    let active = true;
    setLoading(true);
    Promise.all([teamsApi.list(), codingApi.agentPlugins()])
      .then(([teams, plugins]) => {
        if (!active) return;
        setSaved(teams);
        setDraft(teams);
        setProviders(
          plugins
            .filter((plugin) => plugin.kind === 'agent')
            .map((plugin) => ({ id: plugin.id, label: plugin.label })),
        );
        setLoadError(null);
      })
      .catch((cause: unknown) => {
        if (active) setLoadError(errorMessage(cause));
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [revision]);

  const edit = useCallback((next: Team[]) => {
    setDraft(next);
    setJustSaved(false);
  }, []);

  const save = useCallback(() => {
    const sent = draft;
    setSaving(true);
    setSaveError(null);
    teamsApi
      .save(sent)
      .then((teams) => {
        setSaved(teams);
        setDraft((current) => settleDraft(current, sent, teams));
        setJustSaved(true);
      })
      .catch((cause: unknown) => setSaveError(errorMessage(cause)))
      .finally(() => setSaving(false));
  }, [draft]);

  const reload = useCallback(() => setRevision((current) => current + 1), []);
  const problems = useMemo(() => validateTeams(draft, providers), [draft, providers]);

  return {
    loading,
    loadError,
    saveError,
    draft,
    providers,
    problems,
    dirty: isDirty(saved, draft),
    saving,
    saved: justSaved,
    edit,
    save,
    reload,
  };
}
