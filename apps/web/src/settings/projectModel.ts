import type {
  ProjectPatch,
  ProjectSettingsView,
  ProjectTrust,
} from '@fluid-coding/contracts';

/** Local draft for the editable part of a project manifest. Lists stay as text while typing. */
export interface ProjectSettingsDraft {
  defaultTrust: ProjectTrust;
  plugins: string;
  taskProviders: string;
}

export type ProjectSettingsChange =
  | { kind: 'trust'; value: ProjectTrust }
  | { kind: 'plugins'; value: string }
  | { kind: 'taskProviders'; value: string };

export const toText = (values: string[]): string => values.join(', ');

/** Comma-separated input, trimmed and deduplicated; blank entries are ignored. */
export const fromText = (text: string): string[] =>
  Array.from(
    new Set(
      text
        .split(',')
        .map((item) => item.trim())
        .filter((item) => item.length > 0),
    ),
  );

export const draftFromView = (view: ProjectSettingsView): ProjectSettingsDraft => ({
  defaultTrust: view.defaultTrust,
  plugins: toText(view.plugins),
  taskProviders: toText(view.taskProviders),
});

export const changeDraft = (
  draft: ProjectSettingsDraft,
  change: ProjectSettingsChange,
): ProjectSettingsDraft => {
  switch (change.kind) {
    case 'trust':
      return { ...draft, defaultTrust: change.value };
    case 'plugins':
      return { ...draft, plugins: change.value };
    case 'taskProviders':
      return { ...draft, taskProviders: change.value };
  }
};

/** A PATCH replaces the whole settings object, so tags from the view must be carried over. */
export const patchFromView = (
  view: ProjectSettingsView,
  draft: ProjectSettingsDraft,
): ProjectPatch => ({
  settings: {
    defaultTrust: draft.defaultTrust,
    plugins: fromText(draft.plugins),
    tags: [...view.tags],
    taskProviders: fromText(draft.taskProviders),
  },
});

const sameList = (left: string[], right: string[]): boolean =>
  left.length === right.length && left.every((item, index) => item === right[index]);

export const isDirty = (view: ProjectSettingsView, draft: ProjectSettingsDraft): boolean =>
  draft.defaultTrust !== view.defaultTrust ||
  !sameList(fromText(draft.plugins), view.plugins) ||
  !sameList(fromText(draft.taskProviders), view.taskProviders);
