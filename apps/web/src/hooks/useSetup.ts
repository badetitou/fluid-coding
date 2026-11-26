import { useCallback, useEffect, useReducer } from 'react';
import type { SetupGuidedInput, SetupRequest } from '@fluid-coding/contracts';
import { setupApi } from '../api/setup';
import { errorMessage } from '../lib/agentWorkbench';
import { missingPermissions, type SetupMode } from '../lib/setupCore';
import { folderNameFromPath, normalizeFolder } from '../lib/setupFolder';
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
  /** Resolves to the error message, or null when a proposal was received. */
  detect(folder: string): Promise<string | null>;
  describe(): Promise<void>;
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

  const run = useCallback(
    async (mode: SetupMode, guided: SetupGuidedInput, chatText: string): Promise<string | null> => {
      let request: SetupRequest;
      try {
        const built = buildSetupRequest(mode, guided, chatText);
        if (!built.ok) {
          dispatch({ type: 'error', value: built.message });
          return built.message;
        }
        request = built.request;
      } catch (error) {
        dispatch({ type: 'error', value: errorMessage(error) });
        return errorMessage(error);
      }
      dispatch({ type: 'error', value: null });
      dispatch({ type: 'busy', value: true });
      try {
        dispatch({ type: 'proposal', value: await setupApi.propose(request) });
        return null;
      } catch (error) {
        dispatch({ type: 'error', value: errorMessage(error) });
        return errorMessage(error);
      } finally {
        dispatch({ type: 'busy', value: false });
      }
    },
    [],
  );

  const propose = useCallback(
    async () => {
      await run(state.mode, state.guided, state.chatText);
    },
    [run, state.mode, state.guided, state.chatText],
  );

  /** One-field flow: the folder becomes the guided root, the name defaults to its last segment. */
  const detect = useCallback(
    (folder: string) => {
      const root = normalizeFolder(folder);
      const detected = state.status?.detectedWorkspace;
      const known = detected && detected.root === root ? detected.name : '';
      // Empty repos/languages/plugins let the server scan decide, as for any fresh proposal.
      const guided = {
        ...state.guided,
        root,
        name: known || folderNameFromPath(root),
        repos: [],
        languages: [],
        plugins: [],
      };
      dispatch({ type: 'guided', value: guided });
      return run('guided', guided, state.chatText);
    },
    [run, state.guided, state.chatText, state.status],
  );

  const describe = useCallback(
    async () => {
      await run('chat', state.guided, state.chatText);
    },
    [run, state.guided, state.chatText],
  );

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
    detect,
    describe,
    editProposal,
    togglePlugin,
    setPermission: (permission, allowed) => dispatch({ type: 'permission', permission, allowed }),
    apply,
  };
}
