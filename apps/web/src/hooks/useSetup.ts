import { useCallback, useEffect, useReducer } from 'react';
import type { SetupGuidedInput, SetupRequest } from '@fluid-coding/contracts';
import { setupApi } from '../api/setup';
import { errorMessage } from '../lib/agentWorkbench';
import { missingPermissions, type SetupMode } from '../lib/setupCore';
import {
  mergeProposal,
  togglePlugin as togglePluginInProposal,
  type ProposalPatch,
} from '../lib/setupEdit';
import { initialState, setupReducer, type SetupState } from '../lib/setupReducer';
import { buildSetupRequest } from '../lib/setupRequest';

export type { SetupState } from '../lib/setupReducer';

export interface SetupController {
  state: SetupState;
  setMode(mode: SetupMode): void;
  patchGuided(patch: Partial<SetupGuidedInput>): void;
  setChatText(text: string): void;
  propose(): Promise<void>;
  editProposal(patch: ProposalPatch): void;
  togglePlugin(pluginId: string): void;
  setPermission(permission: string, allowed: boolean): void;
  apply(): Promise<void>;
}

/** The single controller shared by the guided form, chat form and review section. */
export function useSetup(): SetupController {
  const [state, dispatch] = useReducer(setupReducer, initialState);

  useEffect(() => {
    let active = true;
    setupApi
      .status()
      .then((status) => {
        if (active) dispatch({ type: 'status', value: status });
      })
      .catch((error: unknown) => {
        if (active) dispatch({ type: 'error', value: errorMessage(error) });
      });
    return () => {
      active = false;
    };
  }, []);

  const propose = useCallback(async () => {
    let request: SetupRequest;
    try {
      const built = buildSetupRequest(state.mode, state.guided, state.chatText);
      if (!built.ok) {
        dispatch({ type: 'error', value: built.message });
        return;
      }
      request = built.request;
    } catch (error) {
      dispatch({ type: 'error', value: errorMessage(error) });
      return;
    }
    dispatch({ type: 'error', value: null });
    dispatch({ type: 'busy', value: true });
    try {
      dispatch({ type: 'proposal', value: await setupApi.propose(request) });
    } catch (error) {
      dispatch({ type: 'error', value: errorMessage(error) });
    } finally {
      dispatch({ type: 'busy', value: false });
    }
  }, [state.mode, state.guided, state.chatText]);

  const editProposal = useCallback(
    (patch: ProposalPatch) => {
      if (!state.proposal) return;
      try {
        dispatch({ type: 'proposal', value: mergeProposal(state.proposal, patch) });
      } catch (error) {
        dispatch({ type: 'error', value: errorMessage(error) });
      }
    },
    [state.proposal],
  );

  const togglePlugin = useCallback(
    (pluginId: string) => {
      if (!state.proposal) return;
      try {
        const knownIds = state.status?.availablePlugins.map((plugin) => plugin.id);
        dispatch({
          type: 'proposal',
          value: togglePluginInProposal(state.proposal, pluginId, knownIds),
        });
      } catch (error) {
        dispatch({ type: 'error', value: errorMessage(error) });
      }
    },
    [state.proposal, state.status],
  );

  const apply = useCallback(async () => {
    if (!state.proposal) return;
    const missing = missingPermissions(
      state.proposal,
      state.allowedPermissions,
      state.status?.availablePlugins ?? [],
    );
    if (missing.length) {
      dispatch({ type: 'error', value: `Allow these permissions before applying: ${missing.join(', ')}.` });
      return;
    }
    dispatch({ type: 'applying', value: true });
    try {
      const result = await setupApi.apply({
        proposal: state.proposal,
        allowPermissions: state.allowedPermissions,
      });
      dispatch({ type: 'applied', value: result });
    } catch (error) {
      dispatch({ type: 'error', value: errorMessage(error) });
    } finally {
      dispatch({ type: 'applying', value: false });
    }
  }, [state.proposal, state.allowedPermissions, state.status]);

  return {
    state,
    setMode: (mode) => dispatch({ type: 'mode', value: mode }),
    patchGuided: (patch) => dispatch({ type: 'guided', value: patch }),
    setChatText: (text) => dispatch({ type: 'chatText', value: text }),
    propose,
    editProposal,
    togglePlugin,
    setPermission: (permission, allowed) => dispatch({ type: 'permission', permission, allowed }),
    apply,
  };
}
