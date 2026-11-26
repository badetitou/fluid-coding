import { useCallback, useEffect, useState } from 'react';
import type { GeneralSettingsView } from '@fluid-coding/contracts';
import { codingApi } from '../../api/coding';
import { forgeApi } from '../../api/forge';
import { settingsApi } from '../../api/settings';
import { errorMessage } from '../../lib/agentWorkbench';
import {
  agentFacts,
  forgeFacts,
  languageFacts,
  llmFacts,
  type ForgeFact,
  type ProviderFact,
} from './model';

export interface AgentFactsState {
  loading: boolean;
  error: string | null;
  agents: ProviderFact[];
  languages: ProviderFact[];
  llms: ProviderFact[];
  general: GeneralSettingsView | null;
  accounts: ForgeFact[];
  accountsLoading: boolean;
  forgeError: string | null;
  reloadAccounts: () => void;
}

/** Loads the server-owned facts once; forge accounts reload after a device-flow connection. */
export function useAgentFacts(): AgentFactsState {
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [agents, setAgents] = useState<ProviderFact[]>([]);
  const [languages, setLanguages] = useState<ProviderFact[]>([]);
  const [llms, setLlms] = useState<ProviderFact[]>([]);
  const [general, setGeneral] = useState<GeneralSettingsView | null>(null);
  const [accounts, setAccounts] = useState<ForgeFact[]>([]);
  const [accountsLoading, setAccountsLoading] = useState(true);
  const [forgeError, setForgeError] = useState<string | null>(null);
  const [revision, setRevision] = useState(0);
  const reloadAccounts = useCallback(() => setRevision((current) => current + 1), []);

  useEffect(() => {
    let active = true;
    Promise.all([codingApi.agentPlugins(), codingApi.languageProviders(), settingsApi.general()])
      .then(([plugins, providers, general]) => {
        if (!active) return;
        setAgents(agentFacts(plugins));
        setLanguages(languageFacts(providers));
        setLlms(llmFacts(general));
        setGeneral(general);
        setError(null);
      })
      .catch((cause: unknown) => {
        if (active) setError(errorMessage(cause));
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, []);

  useEffect(() => {
    let active = true;
    setAccountsLoading(true);
    forgeApi
      .accounts()
      .then((connected) => {
        if (!active) return;
        setAccounts(forgeFacts(connected));
        setForgeError(null);
      })
      .catch((cause: unknown) => {
        if (active) setForgeError(errorMessage(cause));
      })
      .finally(() => {
        if (active) setAccountsLoading(false);
      });
    return () => {
      active = false;
    };
  }, [revision]);

  return {
    loading,
    error,
    agents,
    languages,
    llms,
    general,
    accounts,
    accountsLoading,
    forgeError,
    reloadAccounts,
  };
}
