import {
  generalSettingsPatchSchema,
  generalSettingsViewSchema,
  projectSettingsViewSchema,
  type GeneralSettingsPatch,
  type GeneralSettingsView,
  type ProjectSettingsView,
} from '@fluid-coding/contracts';
import { apiMode, getJson, sendJson } from './client';
import { mockGeneralView, mockPatchGeneral, mockProjectView } from '../lib/settingsMock';

/** Validated seam for settings: mock-first, /api/settings when VITE_API_MODE=server. */
export const settingsApi = {
  general(): Promise<GeneralSettingsView> {
    if (apiMode === 'mock') return Promise.resolve(mockGeneralView());
    return getJson<unknown>('/settings/general').then((value) =>
      generalSettingsViewSchema.parse(value),
    );
  },

  patchGeneral(patch: GeneralSettingsPatch): Promise<GeneralSettingsView> {
    const body = generalSettingsPatchSchema.parse(patch);
    if (apiMode === 'mock') return Promise.resolve(mockPatchGeneral(body));
    return sendJson<unknown>('/settings/general', 'PATCH', body).then((value) =>
      generalSettingsViewSchema.parse(value),
    );
  },

  project(): Promise<ProjectSettingsView> {
    if (apiMode === 'mock') return Promise.resolve(mockProjectView());
    return getJson<unknown>('/settings/project').then((value) =>
      projectSettingsViewSchema.parse(value),
    );
  },
};
